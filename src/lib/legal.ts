// The licence and data notices the app shows: the Apache-2.0 licence, then the documents `legal-snapshot` lists in
// legal/legal-manifest.json (privacy notice and third-party notices). Nothing here is agreed to.
import type { LegalManifest } from "@rightkit/legal/browser";
import manifestJson from "../../legal/legal-manifest.json";

const manifest = manifestJson as LegalManifest;

export const appName = manifest.productName;

/** Every document with its public URL, for the first-run notice and the settings Legal section. */
export const legalDocuments = [
  { title: "Apache License 2.0", url: "https://github.com/Orthic-Labs/stream/blob/main/LICENSE" },
  ...manifest.documents.map((d) => ({ title: d.title, url: d.publicUrl })),
];
