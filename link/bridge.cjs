const { addresses } = require("./interfaces.cjs");
const { start } = require("./server.cjs");
const path = require("node:path"),
  fs = require("node:fs");
const [root, ip] = process.argv.slice(2);
async function run() {
  if (!ip) {
    console.log(JSON.stringify({ addresses: addresses() }));
    return;
  }
  if (
    !addresses().includes(ip) ||
    !path.isAbsolute(root) ||
    !fs.statSync(root).isDirectory() ||
    path.parse(root).root === root ||
    fs.lstatSync(root).isSymbolicLink()
  )
    throw Error("invalid source");
  const session = await start(root, ip);
  console.log(JSON.stringify({ address: session.address, code: session.code }));
  process.stdin.resume();
  process.stdin.on("end", () => session.close().then(() => process.exit(0)));
  setTimeout(() => process.exit(0), 600000);
}
run().catch(() => process.exit(1));
