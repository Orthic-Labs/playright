#!/usr/bin/env node
// Prints the Tauri config overlay for a signed release build (release.yml). Values come from the
// release environment; nothing secret is written (the Apple identity name and the Azure account
// names are not secrets). Usage: signing-config.mjs <runner.os> <tempdir>
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const [os, temp] = process.argv.slice(2);
const need = (name) => {
  const v = process.env[name];
  if (!v) {
    console.error(`::error::${name} is not set in the release environment`);
    process.exit(1);
  }
  return v;
};

const config = { bundle: { createUpdaterArtifacts: false } };

if (os === "macOS") {
  config.bundle.macOS = { signingIdentity: need("APPLE_DEVELOPER_ID"), hardenedRuntime: true, minimumSystemVersion: "14.0" };
} else if (os === "Windows") {
  const metadata = join(temp, "artifact-signing-metadata.json");
  writeFileSync(
    metadata,
    JSON.stringify({
      Endpoint: need("AZURE_ARTIFACT_SIGNING_ENDPOINT"),
      CodeSigningAccountName: need("AZURE_ARTIFACT_SIGNING_ACCOUNT"),
      CertificateProfileName: need("AZURE_ARTIFACT_SIGNING_PROFILE"),
    }),
  );
  config.bundle.windows = {
    signCommand: {
      cmd: need("AZURE_SIGNTOOL_PATH"),
      args: ["sign", "/v", "/fd", "SHA256", "/tr", "http://timestamp.acs.microsoft.com", "/td", "SHA256", "/dlib", need("AZURE_ARTIFACT_SIGNING_DLIB_PATH"), "/dmdf", metadata, "%1"],
    },
  };
} else {
  console.error(`::error::unsupported runner os ${os}`);
  process.exit(1);
}

process.stdout.write(JSON.stringify(config, null, 2));
