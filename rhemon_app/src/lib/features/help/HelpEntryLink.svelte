<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { resolveHelpEntryPath } from './links.ts';

	import type { HelpEntry } from './types.ts';

	interface Props {
		entry: HelpEntry;
	}

	let { entry }: Props = $props();
</script>

<a href={resolveHelpEntryPath(entry)}>{entry.title}</a>
{#if entry.draft}
	<span class="draft">{m.help_policy_draft()}</span>
{/if}

<style>
	a {
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	a:hover {
		text-decoration: underline;
	}

	.draft {
		margin-inline-start: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		font-weight: var(--font-weight-regular);
		white-space: nowrap;
	}
</style>
