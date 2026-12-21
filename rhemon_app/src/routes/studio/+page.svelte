<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import StudioStart from '#lib/features/studio/StudioStart.svelte';
</script>

<svelte:head>
	<title>{m.studio_page_title()}</title>
</svelte:head>

<StudioStart />
