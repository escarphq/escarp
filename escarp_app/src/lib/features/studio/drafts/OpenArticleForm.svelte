<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { readArticleReference } from '../session/article-reference.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import DialogField from '../ui/DialogField.svelte';

	interface Props {
		onopen?: () => void;
	}

	let { onopen }: Props = $props();

	let value = $state('');
	let invalid = $state(false);

	function submit(event: SubmitEvent) {
		event.preventDefault();
		const slug = readArticleReference(value);
		invalid = slug === undefined;
		if (slug === undefined) return;
		onopen?.();
		void goto(resolve('/studio/[slug]', { slug }));
	}
</script>

<form onsubmit={submit}>
	<DialogField
		label="Article address, slug or ID"
		placeholder="https://…/articles/granite"
		hint="Your draft of the article opens if you have one, otherwise the published revision."
		error={invalid ? 'Enter the address of an article, its slug or its ID.' : undefined}
		oninput={() => (invalid = false)}
		bind:value
	/>
	<div class="actions">
		<ActionButton type="submit">Open article</ActionButton>
	</div>
</form>

<style>
	form {
		display: grid;
		gap: var(--studio-gap-4);
	}

	.actions {
		display: flex;
		justify-content: flex-end;
	}
</style>
