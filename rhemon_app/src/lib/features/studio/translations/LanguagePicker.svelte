<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { tick } from 'svelte';
	import { describeLanguage } from '../drafts/languages.ts';
	import { searchLanguages, type LanguageEntry } from './language-search.ts';

	interface Props {
		label: string;
		value: string | undefined;
		unavailable: ReadonlyMap<string, string>;
		hint?: string;
		onchange: (language: string | undefined) => void;
	}

	let { label, value, unavailable, hint, onchange }: Props = $props();

	const id = $props.id();

	let search = $state<string | undefined>();
	let open = $state(false);
	let active = $state<string | undefined>();
	let list: HTMLUListElement | undefined = $state();

	const matches = $derived(open ? searchLanguages(search ?? '') : []);
	const selectable = $derived(matches.filter(({ code }) => !unavailable.has(code)));
	const text = $derived(search ?? (value === undefined ? '' : describeLanguage(value)));

	function optionId(code: string): string {
		return `${id}-${code}`;
	}

	function close() {
		open = false;
		search = undefined;
		active = undefined;
	}

	function choose(code: string) {
		if (unavailable.has(code)) return;
		onchange(code);
		close();
	}

	function handleInput(event: Event & { currentTarget: HTMLInputElement }) {
		search = event.currentTarget.value;
		open = true;
		if (value !== undefined) onchange(undefined);
		active = search.trim() === '' ? undefined : selectable.at(0)?.code;
	}

	async function moveTo(entry: LanguageEntry | undefined) {
		if (!entry) return;
		active = entry.code;
		await tick();
		list?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
	}

	function handleKeydown(event: KeyboardEvent) {
		const index = selectable.findIndex(({ code }) => code === active);
		if (event.key === 'ArrowDown') {
			event.preventDefault();
			if (open) void moveTo(selectable[Math.min(index + 1, selectable.length - 1)]);
			else open = true;
		} else if (event.key === 'ArrowUp' && open) {
			event.preventDefault();
			void moveTo(selectable[Math.max(index - 1, 0)]);
		} else if (event.key === 'Enter' && open) {
			event.preventDefault();
			if (active !== undefined) choose(active);
		} else if (event.key === 'Escape' && open) {
			event.preventDefault();
			event.stopPropagation();
			close();
		}
	}

	function keepFocus(event: PointerEvent | MouseEvent) {
		event.preventDefault();
	}
</script>

<div class="picker">
	<label for={id}>{label}</label>
	<input
		{id}
		type="text"
		role="combobox"
		autocomplete="off"
		spellcheck="false"
		placeholder={m.studio_translation_search()}
		aria-expanded={open}
		aria-controls="{id}-list"
		aria-autocomplete="list"
		aria-activedescendant={active === undefined ? undefined : optionId(active)}
		aria-describedby={hint ? `${id}-hint` : undefined}
		value={text}
		oninput={handleInput}
		onclick={() => (open = true)}
		onkeydown={handleKeydown}
		onblur={close}
	/>
	{#if open}
		{#if matches.length === 0}
			<p class="hint" role="status">
				{m.studio_translation_no_language_match({ search: search ?? '' })}
			</p>
		{/if}
		<ul
			bind:this={list}
			id="{id}-list"
			role="listbox"
			aria-label={label}
			hidden={matches.length === 0}
			onmousedown={keepFocus}
		>
			{#each matches as { code, name, nativeName } (code)}
				{@const reason = unavailable.get(code)}
				<!-- svelte-ignore a11y_click_events_have_key_events -->
				<li
					id={optionId(code)}
					role="option"
					aria-selected={code === active}
					aria-disabled={reason !== undefined}
					onclick={() => choose(code)}
				>
					<span class="name">{name}</span>
					{#if reason}
						<span class="detail">{reason}</span>
					{:else if nativeName && nativeName !== name}
						<bdi class="detail" lang={code}>{nativeName}</bdi>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
	{#if hint}
		<p id="{id}-hint" class="hint">{hint}</p>
	{/if}
</div>

<style>
	.picker {
		display: grid;
		gap: var(--studio-gap-3);
		min-inline-size: 0;
	}

	label {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	input {
		min-inline-size: 0;
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-4);
		border: 1px solid var(--studio-field-border, transparent);
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		user-select: text;
	}

	input:focus {
		box-shadow: inset 0 0 0 1px var(--studio-field-focus, var(--studio-accent));
	}

	input::placeholder {
		color: var(--studio-text-subtle);
	}

	ul {
		max-block-size: 13rem;
		margin: 0;
		padding: var(--studio-gap-2);
		overflow-y: auto;
		border: 1px solid var(--studio-border-strong);
		border-radius: var(--studio-radius);
		list-style: none;
		scrollbar-width: thin;
	}

	li {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--studio-gap-4);
		padding: var(--studio-gap-3) var(--studio-gap-4);
		border-radius: var(--studio-radius);
	}

	li:hover,
	li[aria-selected='true'] {
		background-color: var(--studio-hover);
	}

	li[aria-disabled='true'] {
		background-color: transparent;
		color: var(--studio-text-subtle);
	}

	.name {
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}

	.detail,
	.hint {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.hint {
		line-height: var(--line-height-snug);
	}
</style>
