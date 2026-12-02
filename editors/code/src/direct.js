const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const path = require("node:path");
const execute = promisify(execFile);

async function verifiedCompiler(compiler, ...files) {
  if (![compiler, ...files].every(file => typeof file === "string" && path.isAbsolute(file))) {
    throw new Error("Choose absolute paths for the compiler and program files.");
  }
  const options = { shell: false, windowsHide: true, timeout: 30000, maxBuffer: 1024 * 1024 };
  const version = await execute(compiler, ["--version"], options);
  if (!/^blyxc direct \d+\.\d+\.\d+$/.test(version.stdout.trim())) {
    throw new Error("Select the blyxc executable from a Blyx Direct release.");
  }
  return options;
}

async function checkNative(compiler, source) {
  const options = await verifiedCompiler(compiler, source);
  return execute(compiler, ["check", source], options);
}

async function buildNative(compiler, source, output) {
  const options = await verifiedCompiler(compiler, source, output);
  return execute(compiler, ["build", source, "-o", output], options);
}

module.exports = { buildNative, checkNative };
