<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import X from '@lucide/svelte/icons/x';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { readArticleReference } from '../session/article-reference.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import IconButton from '../ui/IconButton.svelte';

	const session = getStudioSession();
	const titleId = $props.id();

	let dialog: HTMLDialogElement | undefined = $state();
	let value = $state('');
	let invalid = $state(false);

	$effect(() => {
		dialog?.showModal();
	});

	function submit(event: SubmitEvent) {
		event.preventDefault();
		const slug = readArticleReference(value);
		invalid = slug === undefined;
		if (slug === undefined) return;
		dialog?.close();
		void goto(resolve('/studio/[slug]', { slug }));
	}
</script>

<dialog
	bind:this={dialog}
	class="open-article"
	aria-labelledby={titleId}
	onclose={() => (session.openArticleOpen = false)}
	onclick={(event) => {
		if (event.target === dialog) dialog?.close();
	}}
>
	<header class="header">
		<h2 id={titleId}>Open article</h2>
		<IconButton icon={X} label="Close" size="sm" onclick={() => dialog?.close()} />
	</header>
	<form class="body" onsubmit={submit}>
		<label for="{titleId}-reference">Article address, slug or ID</label>
		<input
			id="{titleId}-reference"
			type="text"
			autocomplete="off"
			spellcheck="false"
			placeholder="https://…/articles/granite"
			aria-invalid={invalid}
			aria-describedby="{titleId}-hint"
			bind:value
			oninput={() => (invalid = false)}
		/>
		<p id="{titleId}-hint" class={['hint', { invalid }]}>
			{invalid
				? 'Enter the address of an article, its slug or its ID.'
				: 'Studio opens the published revision. Unsaved changes in this tab are discarded.'}
		</p>
		<div class="actions">
			<button type="button" class="secondary" onclick={() => dialog?.close()}>Cancel</button>
			<button type="submit" class="primary">Open</button>
		</div>
	</form>
</dialog>

<style>
	.open-article {
		inline-size: min(28rem, calc(100vw - 2rem));
		padding: 0;
		border: 0;
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		color: var(--studio-text);
		box-shadow: var(--studio-shadow-menu);
		font-size: var(--studio-font-size);
	}

	.open-article::backdrop {
		background-color: oklch(0% 0 0 / 0.4);
	}

	.header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: var(--studio-gap-4) var(--studio-gap-4) var(--studio-gap-4) var(--studio-gap-6);
		border-block-end: 1px solid var(--studio-border);
	}

	h2 {
		font-size: var(--studio-font-size-title);
	}

	.body {
		display: grid;
		gap: var(--studio-gap-3);
		padding: var(--studio-gap-6);
	}

	label {
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
	}

	input {
		block-size: var(--studio-field-height);
		padding-inline: var(--studio-gap-4);
		border: 1px solid transparent;
		border-radius: var(--studio-radius);
		background-color: var(--studio-field);
		color: var(--studio-text);
		font-size: var(--studio-font-size);
		outline: none;
		user-select: text;
	}

	input:focus {
		box-shadow: inset 0 0 0 1px var(--studio-accent);
	}

	input[aria-invalid='true'] {
		box-shadow: inset 0 0 0 1px var(--studio-danger);
	}

	input::placeholder {
		color: var(--studio-text-subtle);
	}

	.hint {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.hint.invalid {
		color: var(--studio-danger);
	}

	.actions {
		display: flex;
		justify-content: flex-end;
		gap: var(--studio-gap-3);
		margin-block-start: var(--studio-gap-3);
	}

	button {
		block-size: var(--studio-control-height);
		padding-inline: var(--studio-gap-5);
		border-radius: var(--studio-radius);
		font-weight: var(--font-weight-semibold);
	}

	.secondary {
		border: var(--border-width-thin) solid var(--studio-border-strong);
		background-color: var(--studio-raised);
		color: var(--studio-text);
	}

	.primary {
		border: 0;
		background-color: var(--studio-accent);
		color: var(--studio-on-accent);
	}
</style>
