<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import DraftList from '#lib/features/studio/drafts/DraftList.svelte';
	import { EDIT_ROUTES } from '#lib/features/studio/editor-routes.ts';
	import ActionButton from '#lib/features/studio/ui/ActionButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import SimplePage from './SimplePage.svelte';
</script>

<SimplePage title={m.simple_start_title()}>
	<header>
		<h1>{m.simple_start_title()}</h1>
		<ActionButton primary onclick={() => void goto(resolve('/edit/drafts/new'))}>
			{m.simple_start_new()}
		</ActionButton>
	</header>
	<p class="intro">{m.simple_start_intro()}</p>
	<DraftList routes={EDIT_ROUTES} emptyText={m.simple_start_empty()} />
	<p><a href={resolve('/studio')}>{m.simple_start_studio()}</a></p>
</SimplePage>

<style>
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		inline-size: 100%;
	}

	.intro {
		color: var(--color-text-muted);
	}
</style>
