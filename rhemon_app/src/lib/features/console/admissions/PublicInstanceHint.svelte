<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { page } from '$app/state';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

{#if page.data.instance?.access === 'public'}
	<Notice title={m.console_admissions_public_title()}>
		{m.console_admissions_public_text()}
	</Notice>
{/if}
