<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import StudioLoader from '#lib/features/studio/StudioLoader.svelte';
</script>

<svelte:head>
	<title>{m.studio_page_title_profile()}</title>
</svelte:head>

<StudioLoader target={{ kind: 'profile' }} />
