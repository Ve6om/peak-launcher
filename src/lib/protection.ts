// How walled off an instance's game runs, worked out from the instance's own
// choice and Settings. Shared by the instance page badge and its Settings tab.
import type { Instance, Settings } from './types';

export type ProtectionLevel = 'normal' | 'protected' | 'offline';

/**
 * The level a game would launch at.
 * `settingsWhy` is what Settings alone decides for this instance
 * (api.protectionReason): a reason when it would protect it, else null.
 */
export function protectionLevel(
  inst: Pick<Instance, 'protection' | 'protectionNetwork'>,
  settings: Pick<Settings, 'protectionNetwork'>,
  settingsWhy: string | null
): ProtectionLevel {
  const on = inst.protection ? inst.protection === 'on' : !!settingsWhy;
  if (!on) return 'normal';
  return (inst.protectionNetwork ?? settings.protectionNetwork) ? 'protected' : 'offline';
}
