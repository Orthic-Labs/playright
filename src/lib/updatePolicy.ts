/** Who may install an update. Stream is free, so every release is for everyone; the shared default holds feature releases
 * back for a paid licence. */
export const updatePolicy = { isEligible: () => true };
