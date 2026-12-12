// The website runs a copy of Peak in the page so people can look around
// before downloading. Built with PEAK_DEMO=1, it uses the same made-up data
// as `npm run dev`, and anything that would touch the real computer (playing,
// installing, signing in, opening folders) asks people to download Peak.

export const isDemo = import.meta.env.VITE_PEAK_DEMO === '1';

/** Thrown in place of the real result; toasts skip it. */
export const DEMO_STOP = 'peak-demo-stop';

/** Shown where a stopped command would have put its error. */
export const DEMO_TEXT = 'This works in the Peak app. Download it to try it for real.';

export type DemoReason = 'play' | 'install' | 'account' | 'files' | 'change';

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
  skin_upload: 'account',
  open_instance_folder: 'files',
  open_content_folder: 'files',
  open_downloads_folder: 'files',
  export_pack: 'files',
  serverpack_export: 'files',
  create_shortcut: 'files',
  storage_clean: 'files',
  // Editing or removing things. Settings toggles still work (they're gone
  // on reload anyway); everything else asks people to download.
  update_instance: 'change',
  delete_instance: 'change',
  instance_set_group: 'change',
  instance_set_picture: 'change',
  reset_settings: 'change',
  set_autostart: 'change',
  server_save: 'change',
  server_delete: 'change',
  servers_reorder: 'change',
  servers_from_instance: 'change',
  instance_server_add: 'change',
  instance_server_remove: 'change',
  instance_servers_reorder: 'change',
  set_active_account: 'account',
  remove_account: 'account',
  skin_set_model: 'account',
  skin_reset: 'account',
  skin_set_cape: 'account',
  skin_use_saved: 'account',
  skin_history_remove: 'account',
  content_set_enabled: 'change',
  content_remove: 'change',
  content_undo: 'change',
  perf_mods_undo: 'change',
  game_defaults_save: 'change',
  game_defaults_clear: 'change',
  game_defaults_set: 'change',
  world_restore: 'change',
  world_delete_backup: 'change',
  screenshot_trash: 'change',
  screenshot_set_tags: 'change',
  remove_java: 'change',
  modpack_skip_update: 'change',
  modpack_mute_updates: 'change',
  protection_setup: 'change',
  protection_reset: 'change'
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
