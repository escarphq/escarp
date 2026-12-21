<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from './console-access.svelte.ts';
	import ConsolePanel from './ConsolePanel.svelte';

	const access = getConsoleAccess();
</script>

<ConsolePanel
	title={m.console_overview()}
	description={m.console_overview_roles({
		roles: access.roles.map((role) => role.name).join(', ')
	})}
>
	<ul>
		{#each access.sections as section (section.route)}
			<li>
				<h3><a href={resolve(section.route)}>{section.label()}</a></h3>
				<p>{section.description()}</p>
			</li>
		{/each}
	</ul>
</ConsolePanel>

<style>
	ul {
		display: grid;
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--space-1);
		padding-block: var(--space-4);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	h3 {
		font-size: var(--font-size-md);
	}

	p {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
