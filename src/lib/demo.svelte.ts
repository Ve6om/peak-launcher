// The website runs a copy of Peak in the page so people can look around
// before downloading. Built with PEAK_DEMO=1, it uses the same made-up data
// as `npm run dev`, and anything that would touch the real computer (playing,
// installing, signing in, opening folders) asks people to download Peak.

export const isDemo = import.meta.env.VITE_PEAK_DEMO === '1';

/** Thrown in place of the real result; toasts skip it. */
export const DEMO_STOP = 'peak-demo-stop';

/** Shown where a stopped command would have put its error. */
export const DEMO_TEXT = 'This works in the Peak app. Download it to try it for real.';

export type DemoReason = 'play' | 'install' | 'account' | 'files';

const reasons: Record<string, DemoReason> = {
  launch_instance: 'play',
  server_join: 'play',
  instance_server_join: 'play',
  discover_join: 'play',
  open_console_window: 'play',
  install_instance: 'install',
  modpack_install: 'install',
  create_instance: 'install',
  duplicate_instance: 'install',
  content_install: 'install',
  content_install_items: 'install',
  modpack_change_version: 'install',
  perf_mods_add: 'install',
  share_install: 'install',
  import_instances: 'install',
  ms_login_start: 'account',
  add_offline_account: 'account',
  social_sign_in: 'account',
  skin_upload: 'account',
  open_instance_folder: 'files',
  open_content_folder: 'files',
  open_downloads_folder: 'files',
  export_pack: 'files',
  serverpack_export: 'files',
  create_shortcut: 'files',
  storage_clean: 'files'
};

export const demo = $state({ reason: null as DemoReason | null });

/** In the demo, stops a command that needs the real app and says why. */
export function demoStop(cmd: string) {
  if (!isDemo) return;
  const reason = reasons[cmd];
  if (!reason) return;
  demo.reason = reason;
  throw DEMO_STOP;
}
