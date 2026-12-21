<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { readArticleReference } from '#lib/features/articles/article-reference.ts';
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
		const article = readArticleReference(value);
		invalid = article === undefined;
		if (article === undefined) return;
		onopen?.();
		void goto(resolve('/studio/[article]', { article }));
	}
</script>

<form onsubmit={submit}>
	<DialogField
		label={m.studio_open_form_label()}
		placeholder={m.studio_open_form_placeholder()}
		hint={m.studio_open_form_hint()}
		error={invalid ? m.studio_open_form_error() : undefined}
		oninput={() => (invalid = false)}
		bind:value
	/>
	<div class="actions">
		<ActionButton type="submit">{m.studio_command_open_article()}</ActionButton>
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
