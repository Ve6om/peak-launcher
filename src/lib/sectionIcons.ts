// Icons for the side menus in Settings and an instance's Settings tab, by
// section name (the English text, before translation).
import type { Component } from 'svelte';
import { Settings, Package, Boxes, Cpu, SlidersHorizontal, Layers, Rocket, ShieldCheck, SquareTerminal, Wrench, Palette, Gamepad2, HardDrive, Globe, Plug, Info } from '@lucide/svelte';

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export const SECTION_ICONS: Record<string, Component<any>> = {
  General: Settings,
  Appearance: Palette,
  Modpack: Package,
  'Game & mod loader': Boxes,
  'Java & memory': Cpu,
  Game: Gamepad2,
  'Default game settings': SlidersHorizontal,
  Defaults: SlidersHorizontal,
  'Shared packs': Layers,
  Launch: Rocket,
  'Protected play': ShieldCheck,
  Storage: HardDrive,
  Commands: SquareTerminal,
  Network: Globe,
  Integrations: Plug,
  Advanced: Wrench,
  About: Info
};
