// First run (M14, M12): a notice step linking the licence and the privacy notice, with nothing to agree to, then the
// licence step when licensing is configured. `@rightkit/onboarding` owns the flow and its progress (settings key
// `onboarding.state`); the app supplies ports.
import { Onboarding, type PersistedOnboardingState } from "@rightkit/onboarding";
import "@rightkit/onboarding/onboarding.css";
import { appName, legalDocuments } from "./lib/legal";
import { licenseBackend, settings } from "./lib/services";
import { shell } from "./lib/shell";

const notices = legalDocuments.map((d) => ({ ...d, onOpen: () => void shell?.openExternal(d.url) }));

/** True when the stored progress already covers every step this run would show. */
export function setupComplete(state: PersistedOnboardingState | undefined, licensing: boolean): boolean {
  if (!state) return false;
  const done = [...state.completed, ...(state.skippedSteps ?? [])];
  // "legal" is what an install recorded under the earlier agreement step.
  if (!done.includes("notice") && !done.includes("legal")) return false;
  return !licensing || done.includes("license");
}

export default function Setup({ licensing, onDone }: { licensing: boolean; onDone: () => void }) {
  return (
    <Onboarding
      settings={settings}
      legalMode="notice"
      // `trustLine` and `agreementStatement` belong to the agreement gate, which notice mode does not render.
      legal={{ appName, trustLine: "", agreementStatement: "", documents: notices }}
      license={licensing ? licenseBackend : undefined}
      allowSkip={false}
      onComplete={onDone}
    />
  );
}
