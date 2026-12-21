<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import Button from '#lib/components/ui/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { shortenText } from './format.ts';
	import { describeElementKind } from './outline.ts';
	import type { SelectedElement } from './selection.svelte.ts';

	interface Props {
		elements: ReadonlyMap<string, SelectedElement>;
		language: string;
		onremove?: (id: string) => void;
	}

	let { elements, language, onremove }: Props = $props();
</script>

<ul>
	{#each elements.values() as element (element.id)}
		<li>
			<div class="body">
				<p class="kind">
					{describeElementKind(element.kind)}
					{#if element.version}
						<span>· {m.console_redaction_selected_in({ version: element.version })}</span>
					{/if}
				</p>
				{#if element.text}
					<p class="text" lang={language || undefined} dir={getContentDirection(language)}>
						{shortenText(element.text)}
					</p>
				{:else}
					<p class="kind">{m.console_redaction_no_text()}</p>
				{/if}
			</div>
			{#if onremove}
				<Button variant="quiet" onclick={() => onremove(element.id)}>
					{m.console_redaction_deselect()}
					<span class="visually-hidden">{shortenText(element.text, 60)}</span>
				</Button>
			{/if}
		</li>
	{/each}
</ul>

<style>
	ul {
		display: grid;
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		padding-block: var(--space-3);
		border-block-end: var(--border-width-thin) solid var(--color-border);
	}

	.body {
		display: grid;
		flex: 1 1 var(--size-settings-navigation);
		gap: var(--space-1);
		min-inline-size: 0;
	}

	.kind {
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
	}

	.text {
		white-space: pre-line;
		overflow-wrap: anywhere;
	}
</style>
