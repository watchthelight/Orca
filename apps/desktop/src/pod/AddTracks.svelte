<!-- <wtl> project: orca | file: apps/desktop/src/pod/AddTracks.svelte | author: watchthelight </wtl> -->
<!-- Adding tracks: search, and the listener's own library. Search takes a text or a pasted track
     link and finds tracks, and albums and artists where the library can be reached. The library
     shows Liked Songs, playlists and saved albums. An album, a playlist, an artist or Liked
     Songs opens in place, with Add all. It stands where the queue stands, and goes away when it
     is closed. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import type { ArtSource } from "../lib/art";
  import {
    isLibraryFailure,
    type Artist,
    type ArtistRef,
    type LibraryFailure,
    type Shelf,
  } from "../lib/library";
  import type { Player } from "../lib/players";
  import type { Hit, Place, Reach, Refusal, Track } from "../lib/pod";
  import { findFailure, type PodLink } from "../lib/session.svelte";
  import {
    libraryAdd,
    libraryAlbums,
    libraryArtist,
    libraryFind,
    libraryLike,
    libraryLiked,
    libraryPlaylists,
    libraryState,
    libraryTracks,
  } from "../lib/shell";
  import { library as libWords } from "../strings/library";
  import { pod as words } from "../strings/pod";
  import { forget, marksOf, merge, refKey, saysOf, seatSign, wanted, type Known, type WhoIsThere } from "../lib/whohas";
  import Cover from "../ui/Cover.svelte";
  import Icon from "../ui/Icon.svelte";
  import { WAIT_MS } from "../lib/motion";
  import { body } from "../lib/enter";
  import { rowIn } from "../lib/pages";
  import { confirm as felt } from "../strings/confirm";
  import Confirm from "../ui/Confirm.svelte";
  import TrackRow from "./TrackRow.svelte";

  let {
    reach,
    art,
    link,
    off,
    notes = false,
    who = null,
    onclose,
    onrefused,
  }: {
    /**
     * The people in the Pod and what was answered about this side's question, where rows can
     * show who has a track before it is queued (2.5). Null where nobody can be asked.
     */
    who?: WhoIsThere | null;
    reach: Reach | null;
    art: ArtSource;
    link: PodLink;
    /** Why nothing can be added from here right now, or null. */
    off: string | null;
    /** Whether a note can go with a track: the Pod speaks protocol minor 4 (Orca 2.1). */
    notes?: boolean;
    onclose: () => void;
    onrefused: (refusal: Refusal) => void;
  } = $props();

  /** How long the field has to rest before a search goes out. */
  const REST_MS = 280;
  /** How long a list that was moved has to stand before the Pod is asked about its rows. New
   *  results are asked about at once (2.5.1; it was 350 ms for both). */
  const ASK_REST_MS = 150;
  /** A row that got no answer is asked about again this much later at the earliest. */
  const ASK_AGAIN_MS = 15_000;
  /** A note for the next song added, shown to everyone when it starts. 80 characters at most,
   *  as the protocol takes. */
  let note = $state("");
  const NOTE_MAX = 80;

  /** Most tracks one add carries, as the protocol allows. */
  const ADD_BATCH = 50;

  /** This side's service, when it has a library Orca can read. */
  const player = $derived<Player | null>(
    reach?.provider === "spotify" || reach?.provider === "tidal" ? reach.provider : null,
  );
  /** Whether the library can be read now, and why not when it cannot. */
  let reachable = $state<boolean>(false);
  let libraryWhy = $state<string | null>(null);

  let tab = $state<"search" | "library">("search");

  // Search.
  let field = $state<HTMLInputElement | null>(null);
  /** The list that scrolls. */
  let results = $state<HTMLElement | null>(null);
  let text = $state("");
  let hits = $state.raw<Hit[] | null>(null);
  let foundAlbums = $state.raw<Shelf[]>([]);
  let foundArtists = $state.raw<ArtistRef[]>([]);
  /** The text the results on show were found for. */
  let shownFor = $state("");
  let busy = $state(false);
  let notice = $state<string | null>(null);
  let asked = 0;

  // The library.
  let playlists = $state.raw<Shelf[]>([]);
  let playlistsNext = $state<string | null>(null);
  let albums = $state.raw<Shelf[]>([]);
  let albumsNext = $state<string | null>(null);
  let libraryRead = $state(false);
  let libraryBusy = $state(false);

  // What is open in place: a list of tracks, or an artist.
  type Opened =
    | { kind: "shelf"; shelf: Shelf; tracks: Hit[]; next: string | null; busy: boolean }
    | { kind: "artist"; ref: ArtistRef; page: Artist | null; busy: boolean };
  let opened = $state<Opened | null>(null);
  let openNotice = $state<string | null>(null);

  /** Ids of results that went into the queue, so the row can say so. */
  let added = $state<string[]>([]);
  /** Tracks on their way into the queue whose answer has taken longer than a moment. */
  let slow = $state<string[]>([]);
  /** Whether each track id is liked, once read. */
  let liked = $state<Record<string, boolean>>({});
  /** What the last library change that failed came to, in words. */
  let said = $state<string | null>(null);
  /** The last library change that went through, felt in the panel's head. */
  let success = $state<{ said: string | null; stamp: number }>({ said: null, stamp: 0 });
  function feel(words: string): void {
    success = { said: words, stamp: success.stamp + 1 };
  }

  const canSearch = $derived(reach !== null && reach.search !== null);
  const hint = $derived.by(() => {
    if (reach === null) return null;
    if (reach.search === null && !reachable) return words.noCatalog;
    if (reach.search !== null && reach.search !== reach.provider && !reachable) {
      return words.searchOn(words.services[reach.search]);
    }
    return null;
  });

  function why(error: unknown): string {
    const failure: LibraryFailure = isLibraryFailure(error)
      ? error
      : { kind: "failed", detail: String(error) };
    return libWords.failure(failure, player ?? "");
  }

  function looksLikeLink(value: string): boolean {
    return /^(https?:\/\/|spotify:|tidal:)/i.test(value);
  }

  function keyOf(hit: Hit): string {
    const ref = hit.track.refs[0];
    return ref === undefined ? hit.track.title : `${ref.provider}:${ref.id}`;
  }

  /** The track's id on this side's service, for the heart and for playlists. */
  function idOn(hit: Hit): string | null {
    return hit.track.refs.find((ref) => ref.provider === player)?.id ?? null;
  }

  /** A shelf's cover goes through the same loader as a track's. */
  function shelfTrack(name: string): Track {
    return {
      isrc: null,
      title: name,
      artists: [],
      album: null,
      version: null,
      duration_ms: 0,
      explicit: null,
      year: null,
      refs: [],
    };
  }

  /** Reads which of these tracks are liked, fifty at a time, where the library can be reached. */
  async function readLiked(list: Hit[]): Promise<void> {
    if (player === null || !reachable) return;
    const ids = [...new Set(list.map(idOn).filter((id): id is string => id !== null))].filter(
      (id) => !(id in liked),
    );
    for (let at = 0; at < ids.length; at += 50) {
      const part = ids.slice(at, at + 50);
      try {
        const answer = await libraryLiked(player, part);
        const next = { ...liked };
        part.forEach((id, index) => (next[id] = answer[index] === true));
        liked = next;
      } catch {
        // The hearts stay hidden for these tracks.
        return;
      }
    }
  }

  async function look(value: string): Promise<void> {
    const query = value.trim();
    const mine = ++asked;
    notice = null;
    if (query === "") {
      hits = null;
      foundAlbums = [];
      foundArtists = [];
      busy = false;
      return;
    }
    busy = true;
    try {
      let found: Hit[];
      let foundShelves: Shelf[] = [];
      let foundPeople: ArtistRef[] = [];
      if (looksLikeLink(query)) {
        const linked = await link.link(query);
        found = linked.found === null ? [] : [linked.found];
        if (mine === asked && linked.found === null) notice = words.linkNeedsCatalog;
      } else if (player !== null && reachable) {
        const answer = await libraryFind(player, query);
        found = answer.tracks;
        foundShelves = answer.albums;
        foundPeople = answer.artists;
      } else if (canSearch) {
        found = await link.search(query);
      } else {
        found = [];
        notice = words.noCatalog;
      }
      // An answer for an earlier text is dropped.
      if (mine === asked) {
        hits = found;
        foundAlbums = foundShelves;
        foundArtists = foundPeople;
        shownFor = query;
        void readLiked(found);
      }
    } catch (error) {
      if (mine === asked) {
        hits = null;
        foundAlbums = [];
        foundArtists = [];
        notice = isLibraryFailure(error)
          ? why(error)
          : words.findFailure(
              findFailure(error),
              reach?.search === null || reach?.search === undefined ? null : words.services[reach.search],
            );
      }
    } finally {
      if (mine === asked) busy = false;
    }
  }

  $effect(() => {
    const value = text;
    const timer = setTimeout(() => void look(value), REST_MS);
    return () => clearTimeout(timer);
  });

  /** The results on show belong to another text than the one in the field: from the first
   * keystroke, during the rest before the search and while it runs. They cannot be added. */
  const stale = $derived(busy || text.trim() !== shownFor);

  // Who has a track before it is queued (2.5).
  /** What was answered so far, kept for as long as the panel is open. */
  let known = $state.raw<Known>({});
  /** The people the answers are from, to tell when somebody else took a seat. */
  let signs: Record<number, string> = {};
  /** When each row was last asked about, by its name (lib/whohas.ts, refKey). */
  const askedAt = new Map<string, number>();
  /** Whether a question of this side may be open at the Pod. */
  let asking = false;
  /** Counts the times the list was moved, so the rows on show are looked at again. */
  let moved = $state(0);

  $effect(() => {
    const there = who;
    if (there === null) return;
    untrack(() => {
      let next = known;
      const now: Record<number, string> = {};
      for (const person of there.people) {
        const sign = seatSign(person);
        now[person.id] = sign;
        const was = signs[person.id];
        if (was !== undefined && was !== sign) {
          next = forget(next, person.id);
          askedAt.clear();
        }
      }
      signs = now;
      known = merge(next, there.answers);
    });
  });

  /** The tracks of the rows that are on show in the list right now. */
  function onShow(): Track[] {
    if (results === null) return [];
    const frame = results.getBoundingClientRect();
    const byKey = new Map<string, Track>();
    for (const hit of [...(hits ?? []), ...(opened?.kind === "shelf" ? opened.tracks : [])]) {
      const key = refKey(hit.track);
      if (key !== null) byKey.set(key, hit.track);
    }
    const shown: Track[] = [];
    for (const row of results.querySelectorAll<HTMLElement>(".add__body:not([inert]) [data-ref]")) {
      const box = row.getBoundingClientRect();
      if (box.bottom <= frame.top || box.top >= frame.bottom) continue;
      const track = byKey.get(row.dataset.ref ?? "");
      if (track !== undefined) shown.push(track);
    }
    return shown;
  }

  // The Pod is asked about the rows on show: at once when results come (a search, a playlist
  // opened, another tab), and after the list has stood for a moment when it was moved or
  // somebody new is there to answer. A question takes the place of this side's older one at
  // every other side, which then drops what it had not found out yet. So the rows of the open
  // question that still lack an answer go into the next one with the new rows, and no question
  // is sent that would ask nothing new.
  /** Who is there to answer, as text: the Pod's state comes anew with every change in it, and the
   * wait below must not start over with each of them. */
  const seats = $derived(who === null ? null : who.people.map((person) => `${person.id}:${seatSign(person)}`).join("\n"));
  /** The results the Pod was last asked about, to tell new results from a list that moved. */
  let askedFor: { hits: typeof hits; opened: typeof opened; tab: typeof tab } | null = null;
  /** The rows of the question that is open at the Pod, by their names, and when it was sent. */
  let open: { keys: Set<string>; at: number } = { keys: new Set(), at: 0 };
  $effect(() => {
    void [hits, opened, moved, known, tab];
    if (seats === null || stale) return;
    const results = { hits, opened, tab };
    const fresh =
      askedFor === null || askedFor.hits !== hits || askedFor.opened !== opened || askedFor.tab !== tab;
    const timer = setTimeout(
      () => {
        askedFor = results;
        const there = untrack(() => who);
        if (there === null) return;
        const now = Date.now();
        // The open question's rows count as asked a moment ago only for what it is not: its
        // own rows are asked again with the new ones, or the other sides would drop them.
        const still = now - open.at < ASK_AGAIN_MS ? open.keys : new Set<string>();
        const recent = new Set(
          [...askedAt].filter(([key, at]) => now - at < ASK_AGAIN_MS && !still.has(key)).map(([key]) => key),
        );
        const tracks = wanted(onShow(), untrack(() => known), there.people.map((person) => person.id), recent);
        if (!tracks.some((track) => !still.has(refKey(track) ?? ""))) return;
        const keys = new Set(tracks.map((track) => refKey(track) ?? ""));
        for (const key of keys) askedAt.set(key, now);
        open = { keys, at: now };
        asking = true;
        void link.send({ do: "ask", tracks });
      },
      fresh ? 0 : ASK_REST_MS,
    );
    return () => clearTimeout(timer);
  });

  // The question goes with the panel.
  $effect(() => () => {
    if (asking) void link.send({ do: "ask", tracks: [] });
  });

  /**
   * A search is under way while the results of the one before are still on show. They are
   * dimmed, which says it; the line that says it in words is then for the screen reader only.
   * In the list's flow it pushed the rows down for as long as the search took, and they came
   * back up with the answer (scripts/motion/layout-shift.mjs).
   */
  const searchingOver = $derived(
    busy && notice === null && hits !== null && hits.length + foundAlbums.length + foundArtists.length > 0,
  );

  /** What the one status line says: a failure, the search under way, or nothing found. */
  const status = $derived(
    notice ??
      (busy
        ? words.searching
        : hits !== null && hits.length === 0 && foundAlbums.length === 0 && foundArtists.length === 0
          ? words.noResults
          : ""),
  );

  /** Rows whose add has no answer yet, by their keys. A second press on one of them is not a
   *  second add. `slow` cannot say this: it begins after a moment, and a double press is
   *  quicker than that. */
  const sending = new Set<string>();

  /** Adds tracks and says how many the Pod took, and why it stopped when it did. */
  async function add(list: Hit[], place: Place): Promise<{ count: number; why: string | null }> {
    if (off !== null) return { count: 0, why: off };
    let count = 0;
    let why: string | null = null;
    for (let at = 0; at < list.length; at += ADD_BATCH) {
      const part = list.slice(at, at + ADD_BATCH);
      // Each track carries the cover shown here, so the others show it before their own catalog
      // has answered.
      // A cover the protocol would refuse is left out, so it can never stop the add.
      const sendable = (url: string | null): url is string =>
        url !== null && url.length <= 256 && /^https:\/\/[!#-[\]-~]+$/.test(url);
      const tracks = part.map((hit) =>
        sendable(hit.artwork) ? { ...hit.track, artwork: hit.artwork } : hit.track,
      );
      // A host that takes longer than a moment: the rows say that they are on their way.
      const keys = part.map(keyOf);
      for (const key of keys) sending.add(key);
      const timer = setTimeout(() => (slow = [...slow, ...keys]), WAIT_MS);
      // The note goes with the first song of the first part, and is then used up.
      const said = at === 0 && notes ? note.trim() : "";
      const refusal = await link.send({ do: "add", tracks, place, note: said === "" ? null : said });
      if (refusal === null && said !== "") note = "";
      clearTimeout(timer);
      for (const key of keys) sending.delete(key);
      slow = slow.filter((key) => !keys.includes(key));
      if (refusal !== null) {
        onrefused(refusal);
        why = words.refusal(refusal);
        break;
      }
      count += part.length;
      added = [...added, ...part.map(keyOf)];
    }
    return { count, why };
  }

  async function addOne(hit: Hit, place: Place, fromSearch: boolean): Promise<void> {
    // Results of an older text stay on show while a new search runs, and are not added then.
    if (fromSearch && stale) return;
    // The first press has no answer yet: this one would add the track a second time.
    if (sending.has(keyOf(hit))) return;
    await add([hit], place);
  }

  async function toggleLike(hit: Hit): Promise<void> {
    const id = idOn(hit);
    if (player === null || id === null) return;
    const want = !(liked[id] ?? false);
    said = null;
    try {
      await libraryLike(player, id, want);
      liked = { ...liked, [id]: want };
      feel(want ? felt.liked : felt.unliked);
    } catch (error) {
      said = why(error);
    }
  }

  async function addTo(hit: Hit, playlist: Shelf): Promise<void> {
    const id = idOn(hit);
    if (player === null || id === null) return;
    said = null;
    try {
      await libraryAdd(player, playlist.id, [id]);
      feel(libWords.addedTo(playlist.name));
    } catch (error) {
      said = why(error);
    }
  }

  /** The playlists tracks can be added to, once the library was read. */
  const editable = $derived(
    reachable && libraryRead ? playlists.filter((playlist) => playlist.editable) : null,
  );

  async function readLibrary(): Promise<void> {
    if (player === null || !reachable || libraryRead || libraryBusy) return;
    libraryBusy = true;
    try {
      const [mine, saved] = await Promise.all([
        libraryPlaylists(player, null),
        libraryAlbums(player, null),
      ]);
      playlists = mine.items;
      playlistsNext = mine.next;
      albums = saved.items;
      albumsNext = saved.next;
      libraryRead = true;
    } catch (error) {
      libraryWhy = why(error);
    }
    libraryBusy = false;
  }

  async function moreOf(kind: "playlists" | "albums"): Promise<void> {
    if (player === null) return;
    libraryBusy = true;
    try {
      if (kind === "playlists" && playlistsNext !== null) {
        const page = await libraryPlaylists(player, playlistsNext);
        playlists = [...playlists, ...page.items];
        playlistsNext = page.next;
      } else if (kind === "albums" && albumsNext !== null) {
        const page = await libraryAlbums(player, albumsNext);
        albums = [...albums, ...page.items];
        albumsNext = page.next;
      }
    } catch (error) {
      libraryWhy = why(error);
    }
    libraryBusy = false;
  }

  const likedShelf: Shelf = {
    kind: "liked",
    id: "",
    name: libWords.liked,
    by: null,
    count: null,
    artwork: null,
    editable: false,
  };

  /**
   * Where the first list stood when something in it was opened, and what was pressed: Back
   * puts the list and the keyboard focus there again. An album opened from an artist keeps
   * the first list's place, which is where Back goes.
   */
  let cameFrom: { top: number; opener: string | null } | null = null;

  /** The one body of results that is on show: a change of it is one crossing (lib/enter.ts). */
  const bodyKey = $derived(
    opened === null ? `tab:${tab}` : opened.kind === "shelf" ? `shelf:${opened.shelf.kind}:${opened.shelf.id}` : `artist:${opened.ref.id}`,
  );

  // The body that leaves stays where it was seen while it fades. Without this it would be
  // moved first, by the tabs and the search field going from above it or by the list's new
  // scroll place, and fade from there.
  let leaving: { body: HTMLElement; top: number } | null = null;
  $effect.pre(() => {
    void bodyKey;
    // Before the page changes: the body on show, and where it is drawn.
    const now = results?.querySelector<HTMLElement>(".add__body:not([inert])") ?? null;
    leaving = now === null ? null : { body: now, top: now.getBoundingClientRect().top };
  });
  $effect(() => {
    void bodyKey;
    // Before the next picture, after the list has its new scroll place.
    requestAnimationFrame(() => {
      const left = leaving;
      leaving = null;
      if (left === null || !left.body.isConnected || !left.body.inert) return;
      const moved = left.top - left.body.getBoundingClientRect().top;
      if (Math.abs(moved) > 0.5) left.body.style.translate = `0 ${moved}px`;
    });
  });

  function leaveList(): void {
    if (opened === null) {
      const pressed = document.activeElement;
      cameFrom = {
        top: results?.scrollTop ?? 0,
        opener: pressed instanceof HTMLElement ? (pressed.dataset.opens ?? null) : null,
      };
    }
    // What was opened begins at its top.
    void tick().then(() => {
      if (results !== null) results.scrollTop = 0;
    });
  }

  async function openShelf(shelf: Shelf): Promise<void> {
    if (player === null) return;
    leaveList();
    openNotice = null;
    addAllSaid = null;
    opened = { kind: "shelf", shelf, tracks: [], next: null, busy: true };
    await moreTracks();
  }

  async function moreTracks(): Promise<void> {
    const now = opened;
    if (player === null || now === null || now.kind !== "shelf") return;
    now.busy = true;
    try {
      const from = now.tracks.length === 0 ? null : now.next;
      const page = await libraryTracks(player, now.shelf.kind, now.shelf.id, from);
      if (opened !== now) return;
      now.tracks = [...now.tracks, ...page.items];
      now.next = page.next;
      void readLiked(page.items);
    } catch (error) {
      if (opened === now) openNotice = why(error);
    }
    if (opened === now) now.busy = false;
  }

  async function openArtist(ref: ArtistRef): Promise<void> {
    if (player === null) return;
    leaveList();
    openNotice = null;
    addAllSaid = null;
    opened = { kind: "artist", ref, page: null, busy: true };
    const now = opened;
    try {
      const page = await libraryArtist(player, ref.id);
      if (opened !== now || now.kind !== "artist") return;
      now.page = page;
      void readLiked(page.top);
    } catch (error) {
      if (opened === now) openNotice = why(error);
    }
    if (opened === now) now.busy = false;
  }

  let addAllSaid = $state<string | null>(null);
  /** An Add all is under way. A second press would read the list and add it a second time. */
  let addingAll = $state(false);
  /** Adds a whole list. An open album, playlist or Liked Songs is read to its end first: the
   * service sends it a page at a time, and Add all means every track, not the ones on show. */
  async function addAll(list: Hit[], whole = false): Promise<void> {
    if (off !== null || addingAll) return;
    addingAll = true;
    addAllSaid = libWords.addingAll;
    const now = opened;
    try {
      if (whole && now !== null && now.kind === "shelf") {
        while (now.next !== null && opened === now && openNotice === null) {
          const before = now.tracks.length;
          await moreTracks();
          if (now.tracks.length === before) break;
        }
        if (opened !== now || openNotice !== null) return;
        list = now.tracks;
      }
      const { count, why } = await add(list, { at: "end" });
      // The line belongs to the list it was asked in. Under another one it would count
      // tracks that are not there.
      if (opened !== now) return;
      addAllSaid =
        count === list.length
          ? libWords.addedAll(count)
          : libWords.addAllPartly(count, list.length, why);
    } finally {
      addingAll = false;
      // Left where it was asked: "Adding" may not stay on a list that did not ask for it.
      if (opened !== now && addAllSaid === libWords.addingAll) addAllSaid = null;
    }
  }

  function back(): void {
    if (opened !== null) {
      opened = null;
      openNotice = null;
      addAllSaid = null;
      const from = cameFrom;
      cameFrom = null;
      if (from === null) return;
      // The first list is back in the page after this: it stands where it stood, and the
      // focus is on what was pressed, if that is still there.
      void tick().then(() => {
        if (results === null) return;
        results.scrollTop = from.top;
        if (from.opener === null) return;
        for (const one of results.querySelectorAll<HTMLElement>("[data-opens]")) {
          // The body that leaves is still in the page for a moment, and inert.
          if (one.dataset.opens === from.opener && one.closest("[inert]") === null) {
            one.focus({ preventScroll: true });
            break;
          }
        }
      });
    } else {
      onclose();
    }
  }

  onMount(() => {
    field?.focus();
    void (async () => {
      if (player === null) return;
      try {
        const state = await libraryState(player);
        reachable = state.signed_in && !state.sign_in_again;
        if (!reachable) {
          const kind = state.signed_in
            ? "sign_in_again"
            : state.through_player
              ? "player_closed"
              : "not_signed_in";
          libraryWhy = libWords.failure({ kind }, player);
        } else {
          void readLibrary();
        }
      } catch (error) {
        libraryWhy = why(error);
      }
    })();
  });
</script>

{#snippet shelfRow(shelf: Shelf)}
  <li use:rowIn>
    <button
      class="shelf corner"
      type="button"
      data-opens={`${shelf.kind}:${shelf.id}`}
      onclick={() => void openShelf(shelf)}
    >
      {#if shelf.kind === "liked"}
        <span class="shelf__liked corner" aria-hidden="true"><Icon name="heart-on" size={18} /></span>
      {:else}
        <Cover
          load={() => art.thumb(shelfTrack(shelf.name), shelf.artwork)}
          key={`${shelf.kind}:${shelf.id}`}
        />
      {/if}
      <span class="shelf__text">
        <span class="shelf__name">{shelf.name}</span>
        {#if shelf.by !== null || shelf.count !== null}
          <span class="shelf__by">
            {[shelf.by, shelf.count === null ? null : libWords.count(shelf.count)]
              .filter((part) => part !== null)
              .join(", ")}
          </span>
        {/if}
      </span>
    </button>
  </li>
{/snippet}

{#snippet artistRow(person: ArtistRef)}
  <li use:rowIn>
    <button
      class="shelf corner"
      type="button"
      data-opens={`artist:${person.id}`}
      onclick={() => void openArtist(person)}
    >
      <span class="shelf__round">
        <Cover
          load={() => art.thumb(shelfTrack(person.name), person.artwork)}
          key={`artist:${person.id}`}
        />
      </span>
      <span class="shelf__text">
        <span class="shelf__name">{person.name}</span>
        <span class="shelf__by">{libWords.artist}</span>
      </span>
    </button>
  </li>
{/snippet}

{#snippet tracks(list: Hit[], fromSearch: boolean)}
  <ul class="add__list" class:add__list--stale={fromSearch && stale}>
    {#each list as hit, index (`${keyOf(hit)}:${index}`)}
      {@const id = idOn(hit)}
      {@const marks = who === null ? null : marksOf(hit.track, known, who.people, who.you, who.picture)}
      <TrackRow
        {hit}
        key={`${keyOf(hit)}-${index}`}
        {art}
        done={added.includes(keyOf(hit))}
        pending={slow.includes(keyOf(hit))}
        off={off ?? (fromSearch && stale ? words.searching : null)}
        liked={id !== null && id in liked ? (liked[id] ?? null) : null}
        playlists={id === null ? null : editable}
        has={marks}
        hasSaid={marks === null || who === null ? "" : saysOf(marks, who.you, words.has)}
        heartRoom={id !== null && player !== null && reachable}
        playlistRoom={id !== null && reachable}
        onadd={(place) => void addOne(hit, place, fromSearch)}
        onlike={() => void toggleLike(hit)}
        onaddto={(playlist) => void addTo(hit, playlist)}
      />
    {/each}
  </ul>
{/snippet}

{#snippet allButton(list: Hit[], whole: boolean)}
  <button
    class="button button--line corner add__all"
    type="button"
    aria-disabled={off !== null || addingAll}
    title={off ?? undefined}
    onclick={() => void addAll(list, whole)}
  >
    {libWords.addAll}
  </button>
{/snippet}

<section class="add" aria-labelledby="add-title">
  <header class="add__head">
    <button
      class="icon-button corner"
      type="button"
      aria-label={opened === null ? words.close : libWords.back}
      title={opened === null ? words.close : libWords.back}
      onclick={back}
    >
      <Icon name="arrow-left" />
    </button>
    <h2 id="add-title" class="add__title">
      {#if opened === null}
        {words.addTracks}
      {:else if opened.kind === "shelf"}
        {opened.shelf.name}
      {:else}
        {opened.ref.name}
      {/if}
    </h2>
    <span class="add__felt"><Confirm said={success.said} stamp={success.stamp} /></span>
  </header>

  {#if opened === null}
    <div class="add__tabs" role="tablist" aria-label={words.addTracks}>
      <button
        class="add__tab corner"
        class:add__tab--on={tab === "search"}
        type="button"
        role="tab"
        aria-selected={tab === "search"}
        onclick={() => {
          tab = "search";
          queueMicrotask(() => field?.focus());
        }}
      >
        {libWords.search}
      </button>
      <button
        class="add__tab corner"
        class:add__tab--on={tab === "library"}
        type="button"
        role="tab"
        aria-selected={tab === "library"}
        disabled={player === null}
        onclick={() => {
          tab = "library";
          void readLibrary();
        }}
      >
        {libWords.yours}
      </button>
    </div>
  {:else}
    <div></div>
  {/if}

  {#if opened === null && tab === "search"}
    <div class="add__entry">
      <span class="add__glass"><Icon name="search" size={18} /></span>
      <input
        class="field corner add__field"
        type="text"
        spellcheck="false"
        autocomplete="off"
        aria-label={words.searchField}
        placeholder={words.searchField}
        bind:this={field}
        bind:value={text}
        onkeydown={(event) => {
          if (event.key === "Escape") onclose();
        }}
      />
    </div>
  {:else}
    <div></div>
  {/if}
  {#if hint !== null && opened === null && tab === "search"}
    <p class="note add__hint">{hint}</p>
  {:else}
    <div></div>
  {/if}

  <div
    class="add__results"
    aria-busy={busy || libraryBusy || (opened?.busy ?? false)}
    bind:this={results}
    onscroll={() => (moved += 1)}
  >
    <!-- Always there, so a change of its words is announced. -->
    <p class="note add__state" class:add__state--empty={said === null} role="status">{said ?? ""}</p>

    <!-- One body at a time: the search's results, the library, or what was opened. A change of
         it is one crossing in one place, and its rows do not fade again inside it. -->
    {#key bodyKey}
    <div
      class="add__body"
      transition:body
      onintrostart={(event) => event.currentTarget.setAttribute("data-arriving", "")}
      onintroend={(event) => event.currentTarget.removeAttribute("data-arriving")}
    >
    {#if opened !== null}
      {#if openNotice !== null}
        <p class="note add__line">{openNotice}</p>
      {:else if opened.kind === "shelf"}
        {@const shelf = opened.shelf}
        {@const list = opened.tracks}
        <div class="add__bar">
          <!-- Liked Songs is named by the title alone. -->
          <span class="note">
            {#if shelf.kind !== "liked"}
              {shelf.kind === "album" ? libWords.album : libWords.playlist}{shelf.by !== null
                ? `, ${libWords.by(shelf.by)}`
                : ""}
            {/if}
          </span>
          {#if list.length > 0}{@render allButton(list, true)}{/if}
        </div>
        {#if addAllSaid !== null}
          <p class="note add__line" role="status">{addAllSaid}</p>
        {/if}
        {#if list.length > 0}
          {@render tracks(list, false)}
        {:else if !opened.busy}
          <p class="note add__line">{libWords.empty}</p>
        {/if}
        {#if opened.busy}
          <p class="note add__line">{libWords.loading}</p>
        {:else if opened.next !== null}
          <button
            class="button button--quiet corner add__more"
            type="button"
            onclick={() => void moreTracks()}
          >
            {libWords.more}
          </button>
        {/if}
      {:else if opened.busy}
        <p class="note add__line">{libWords.loading}</p>
      {:else if opened.page !== null}
        {@const page = opened.page}
        {#if page.top.length > 0}
          <div class="add__bar">
            <h3 class="add__group">{libWords.popular}</h3>
            {@render allButton(page.top, false)}
          </div>
          {#if addAllSaid !== null}
            <p class="note add__line" role="status">{addAllSaid}</p>
          {/if}
          {@render tracks(page.top, false)}
        {/if}
        {#if page.albums.length > 0}
          <h3 class="add__group">{libWords.albums}</h3>
          <ul class="add__list">
            {#each page.albums as shelf (shelf.id)}{@render shelfRow(shelf)}{/each}
          </ul>
        {/if}
      {/if}
    {:else if tab === "search"}
      <p class="note add__state" class:add__state--empty={status === "" || searchingOver} role="status">{status}</p>
      {#if notice === null && hits !== null}
        {#if hits.length > 0}
          {#if foundAlbums.length > 0 || foundArtists.length > 0}
            <h3 class="add__group">{libWords.tracks}</h3>
          {/if}
          {@render tracks(hits, true)}
        {/if}
        {#if foundArtists.length > 0}
          <h3 class="add__group">{libWords.artists}</h3>
          <ul class="add__list" class:add__list--stale={stale}>
            {#each foundArtists as person (person.id)}{@render artistRow(person)}{/each}
          </ul>
        {/if}
        {#if foundAlbums.length > 0}
          <h3 class="add__group">{libWords.albums}</h3>
          <ul class="add__list" class:add__list--stale={stale}>
            {#each foundAlbums as shelf (shelf.id)}{@render shelfRow(shelf)}{/each}
          </ul>
        {/if}
      {/if}
    {:else if !reachable}
      <p class="note add__line">
        {libraryWhy ?? libWords.libraryOff(player === null ? "" : words.services[player])}
      </p>
    {:else}
      {#if libraryWhy !== null}
        <p class="note add__line">{libraryWhy}</p>
      {/if}
      <ul class="add__list">{@render shelfRow(likedShelf)}</ul>
      <h3 class="add__group">{libWords.playlists}</h3>
      {#if libraryRead && playlists.length === 0}
        <p class="note add__line">{libWords.empty}</p>
      {/if}
      <ul class="add__list">
        {#each playlists as shelf (shelf.id)}{@render shelfRow(shelf)}{/each}
      </ul>
      {#if playlistsNext !== null}
        <button
          class="button button--quiet corner add__more"
          type="button"
          disabled={libraryBusy}
          onclick={() => void moreOf("playlists")}
        >
          {libWords.more}
        </button>
      {/if}
      <h3 class="add__group">{libWords.albums}</h3>
      {#if libraryRead && albums.length === 0}
        <p class="note add__line">{libWords.empty}</p>
      {/if}
      <ul class="add__list">
        {#each albums as shelf (shelf.id)}{@render shelfRow(shelf)}{/each}
      </ul>
      {#if albumsNext !== null}
        <button
          class="button button--quiet corner add__more"
          type="button"
          disabled={libraryBusy}
          onclick={() => void moreOf("albums")}
        >
          {libWords.more}
        </button>
      {/if}
      {#if libraryBusy && !libraryRead}
        <p class="note add__line">{libWords.loading}</p>
      {/if}
    {/if}
    </div>
    {/key}
  </div>

  <!-- Under the list, where nothing above it can move it: the tabs and the search field come
       and go with what is on show. -->
  {#if notes}
    <label class="add__note">
      <span class="note">{words.note.label}</span>
      <input
        class="field corner add__note-field"
        type="text"
        maxlength={NOTE_MAX}
        autocomplete="off"
        placeholder={words.note.placeholder}
        title={words.note.hint}
        bind:value={note}
      />
    </label>
  {:else}
    <div></div>
  {/if}
</section>

<style>
  .add {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto auto auto auto minmax(0, 1fr) auto;
  }

  /* A note for the next song added (Orca 2.1). */
  .add__note {
    display: grid;
    gap: 2px;
    margin: var(--s2) var(--s1) var(--s1) var(--s2);
  }

  .add__note-field {
    width: 100%;
  }

  .add__head {
    display: flex;
    align-items: center;
    gap: var(--s1);
    height: 40px;
    margin-left: calc(-1 * var(--s1));
    min-width: 0;
  }

  .add__felt {
    margin-left: auto;
    padding-right: var(--s1);
  }

  .add__title {
    font: var(--text-heading);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .add__tabs {
    display: flex;
    gap: var(--s1);
    margin: var(--s2) var(--s1) 0 var(--s2);
  }

  .add__tab {
    --r: var(--r-control);
    border: 0;
    background: transparent;
    transition:
      background-color var(--t-press) var(--ease),
      color var(--t-press) var(--ease),
      scale var(--t-state) var(--ease);
    height: 32px;
    padding: 0 var(--s3);
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
  }

  .add__tab:hover:not(:disabled) {
    background: var(--wash);
  }

  .add__tab:active:not(:disabled) {
    scale: 0.97;
    transition-duration: var(--t-press);
  }

  .add__tab--on {
    background: var(--wash-strong);
    color: var(--fg);
  }

  .add__tab:disabled {
    opacity: 0.5;
  }

  .add__entry {
    position: relative;
    margin: var(--s2) var(--s1) 0 var(--s2);
  }

  .add__glass {
    position: absolute;
    inset: 0 auto 0 var(--s3);
    display: grid;
    place-items: center;
    color: var(--fg-soft);
    pointer-events: none;
  }

  .add__field {
    height: 40px;
    padding-left: calc(var(--s3) + 18px + var(--s2));
  }

  .add__hint {
    margin: var(--s2) var(--s2) 0;
  }

  .add__results {
    min-height: 0;
    margin-top: var(--s3);
    /* One column, the bodies in one cell: while two cross they stand in the same place. */
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--rule) transparent;
  }

  .add__body {
    grid-area: 2 / 1;
    min-width: 0;
  }

  .add__state {
    grid-area: 1 / 1;
    padding: var(--s2);
    user-select: text;
    -webkit-user-select: text;
  }

  /* Kept in place for the screen reader, out of the way for the eye. */
  .add__state--empty {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    padding: 0;
  }

  .add__line {
    padding: var(--s2);
  }

  .add__group {
    margin: var(--s4) var(--s2) var(--s1);
    font: var(--text-meta);
    font-weight: 600;
    color: var(--fg-soft);
  }

  .add__bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s2);
    padding: 0 var(--s2) var(--s2);
  }

  .add__bar .add__group {
    margin: 0;
  }

  .add__all {
    height: 28px;
    padding: 0 var(--s3);
    font: var(--text-meta);
    font-weight: 600;
  }

  .add__more {
    margin: var(--s1) var(--s2);
    height: 28px;
    padding: 0 var(--s3);
    font: var(--text-meta);
  }

  /* Results that are being replaced dim, and come back as the new ones arrive. */
  .add__list {
    list-style: none;
    margin: 0;
    padding: 0;
    transition: opacity var(--t-state) var(--ease);
  }

  .add__list--stale {
    opacity: 0.55;
  }

  .shelf {
    --r: var(--r-row);
    border: 0;
    background: transparent;
    transition: background-color var(--t-press) var(--ease);
    display: flex;
    align-items: center;
    gap: var(--s3);
    width: 100%;
    height: 56px;
    padding: 0 var(--s2);
    text-align: left;
    color: var(--fg);
  }

  .shelf:hover,
  .shelf:focus-visible {
    background: var(--wash);
  }

  .shelf__liked {
    --r: var(--r-thumb);
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    background: var(--wash-strong);
  }

  .shelf__round {
    flex: none;
    display: block;
    border-radius: 50%;
    overflow: hidden;
  }

  .shelf__text {
    flex: 1;
    min-width: 0;
    display: grid;
  }

  .shelf__name,
  .shelf__by {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .shelf__name {
    font: var(--text-strong);
    font-weight: 500;
  }

  .shelf__by {
    font: var(--text-meta);
    color: var(--fg-soft);
  }

  @media (prefers-reduced-motion: reduce) {
    .add__list,
    .add__tab,
    .shelf {
      transition: none;
    }
  }
</style>
