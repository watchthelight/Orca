<!-- <wtl> project: orca | file: apps/desktop/src/ui/FriendFace.svelte | author: watchthelight </wtl> -->
<!-- A friend or a listed host as the report service knows them: their picture when they keep
     one there, else their color and first letter. -->
<script lang="ts">
  import { friendsPicture } from "../lib/shell";
  import type { Person } from "../lib/friends";
  import Avatar from "./Avatar.svelte";

  let { person, size = 36 }: { person: Person; size?: number } = $props();

  let picture = $state<string | null>(null);
  const wanted = $derived(person.has_picture ? person.id : null);

  $effect(() => {
    const id = wanted;
    picture = null;
    if (id === null) return;
    let url: string | null = null;
    let stale = false;
    friendsPicture(id).then(
      (bytes) => {
        if (stale || bytes.byteLength === 0) return;
        url = URL.createObjectURL(new Blob([bytes], { type: "image/webp" }));
        picture = url;
      },
      () => {},
    );
    return () => {
      stale = true;
      if (url !== null) URL.revokeObjectURL(url);
    };
  });
</script>

<Avatar name={person.name} hue={person.hue} {size} picture={picture} />
