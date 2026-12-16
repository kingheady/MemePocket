const os = require("node:os");
function addresses() {
  return Object.values(os.networkInterfaces())
    .flat()
    .filter(
      (n) =>
        !n.internal &&
        n.family === "IPv4" &&
        /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(n.address),
    )
    .map((n) => n.address);
}

module.exports = { addresses };
