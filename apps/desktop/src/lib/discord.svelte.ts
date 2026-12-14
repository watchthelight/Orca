// <wtl> project: orca | file: apps/desktop/src/lib/discord.svelte.ts | author: watchthelight </wtl>
// The switch for Orca in Discord's activity status, kept on this computer (lib/profile.ts). The
// app tells the shell what to show (App.svelte); Settings reads and moves the switch.

import { discordKept, storeDiscord } from "./profile";

class DiscordPresence {
  #on = $state(discordKept());

  get on(): boolean {
    return this.#on;
  }

  /** Keeps the choice; throws when it could not be kept, and then nothing changed. */
  set(on: boolean): void {
    storeDiscord(on);
    this.#on = on;
  }
}

export const discordPresence = new DiscordPresence();
