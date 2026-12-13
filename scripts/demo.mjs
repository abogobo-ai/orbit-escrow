// OrbitEscrow end-to-end demo on Stellar TESTNET.
// Creates client/freelancer/arbiter accounts (friendbot), uploads the
// contract WASM, deploys, initializes a 3-milestone escrow in native XLM,
// funds it, releases milestone 1, disputes milestone 2, arbiter refunds it.
// Prints every tx hash. Secrets are saved to .keys.json (mode 600, gitignored).
import {
  Keypair, Networks, TransactionBuilder, Operation, Asset, Address,
  rpc, xdr, nativeToScVal, scValToNative, hash,
} from "@stellar/stellar-sdk";
import { readFileSync, writeFileSync, existsSync, chmodSync } from "node:fs";
import { randomBytes } from "node:crypto";

const RPC_URL = process.env.SOROBAN_RPC || "https://soroban-testnet.stellar.org";
const PASSPHRASE = Networks.TESTNET;
const server = new rpc.Server(RPC_URL);
const WASM_PATH = new URL(
  "../target/wasm32v1-none/release/orbit_escrow.wasm", import.meta.url).pathname;
const KEYS_PATH = new URL("../.keys.json", import.meta.url).pathname;
const XLM = 10_000_000n; // stroops
async function retry(fn, label) {
  for (let i = 0; ; i++) {
    try { return await fn(); }
    catch (e) { if (i >= 6) throw e; console.log(`retry ${label} (${e.code || e.message})`); await new Promise(r => setTimeout(r, 3000)); }
  }
}

async function friendbot(pub) {
  const r = await fetch(`https://friendbot.stellar.org/?addr=${pub}`);
  if (!r.ok && r.status !== 400) throw new Error(`friendbot ${r.status}`);
}

async function loadKeys() {
  if (existsSync(KEYS_PATH)) return JSON.parse(readFileSync(KEYS_PATH, "utf8"));
  const keys = {};
  for (const role of ["client", "freelancer", "arbiter"]) {
    const kp = Keypair.random();
    keys[role] = { public: kp.publicKey(), secret: kp.secret() };
    await friendbot(kp.publicKey());
    console.log(`${role}: ${kp.publicKey()} (funded by friendbot)`);
  }
  writeFileSync(KEYS_PATH, JSON.stringify(keys, null, 2));
  chmodSync(KEYS_PATH, 0o600);
  return keys;
}

async function send(sourceKp, op, label) {
  const account = await retry(() => server.getAccount(sourceKp.publicKey()), "getAccount");
  let tx = new TransactionBuilder(account, { fee: "1000000", networkPassphrase: PASSPHRASE })
    .addOperation(op).setTimeout(120).build();
  const sim = await retry(() => server.simulateTransaction(tx), "simulate");
  if (rpc.Api.isSimulationError(sim)) throw new Error(`${label} sim: ${sim.error}`);
  tx = rpc.assembleTransaction(tx, sim).build();
  tx.sign(sourceKp);
  const sent = await retry(() => server.sendTransaction(tx), "send");
  if (sent.status === "ERROR") throw new Error(`${label}: ${JSON.stringify(sent.errorResult)}`);
  let got;
  for (let i = 0; i < 30; i++) {
    got = await retry(() => server.getTransaction(sent.hash), "getTx");
    if (got.status !== "NOT_FOUND") break;
    await new Promise(r => setTimeout(r, 2000));
  }
  if (got.status !== "SUCCESS") throw new Error(`${label} tx ${sent.hash}: ${got.status}`);
  console.log(`${label}: tx ${sent.hash}`);
  return { hash: sent.hash, result: got.returnValue };
}

const addr = (pub) => new Address(pub).toScVal();
const invoke = (contractId, method, args) =>
  Operation.invokeContractFunction({ contract: contractId, function: method, args });

async function main() {
  const keys = await loadKeys();
  const client = Keypair.fromSecret(keys.client.secret);
  const freelancer = Keypair.fromSecret(keys.freelancer.secret);
  const arbiter = Keypair.fromSecret(keys.arbiter.secret);

  const wasm = readFileSync(WASM_PATH);
  const wasmHash = hash(wasm);
  await send(client, Operation.uploadContractWasm({ wasm }), "upload wasm");

  const salt = randomBytes(32);
  const deploy = await send(client, Operation.createCustomContract({
    address: new Address(client.publicKey()), wasmHash, salt,
  }), "deploy contract");
  const contractId = Address.fromScVal(deploy.result).toString();
  console.log(`contract: ${contractId}`);

  const nativeSac = Asset.native().contractId(PASSPHRASE);
  const latest = await retry(() => server.getLatestLedger(), "latest");
  const deadline = latest.sequence + 100_000; // ~5-6 days of ledgers
  const milestones = [2n * XLM, 3n * XLM, 5n * XLM]; // 10 XLM total
  await send(client, invoke(contractId, "initialize", [
    addr(client.publicKey()), addr(freelancer.publicKey()), addr(arbiter.publicKey()),
    addr(nativeSac),
    xdr.ScVal.scvVec(milestones.map(m => nativeToScVal(m, { type: "i128" }))),
    nativeToScVal(deadline, { type: "u32" }),
  ]), "initialize (2+3+5 XLM milestones)");
  await send(client, invoke(contractId, "fund", []), "fund escrow (10 XLM)");
  await send(client, invoke(contractId, "release", [nativeToScVal(0, { type: "u32" })]),
    "release milestone 1 -> freelancer");
  await send(client, invoke(contractId, "dispute",
    [nativeToScVal(1, { type: "u32" }), addr(client.publicKey())]), "dispute milestone 2");
  await send(arbiter, invoke(contractId, "resolve",
    [nativeToScVal(1, { type: "u32" }), nativeToScVal(false)]),
    "arbiter refunds milestone 2 -> client");

  const state = await send(client, invoke(contractId, "milestone_states", []), "read states");
  console.log("milestone states (0 pending,1 released,2 claimed,3 disputed,4 refunded):",
    scValToNative(state.result));
  console.log(`\nExplorer: https://stellar.expert/explorer/testnet/contract/${contractId}`);
}

main().catch(e => { console.error(e); process.exit(1); });
