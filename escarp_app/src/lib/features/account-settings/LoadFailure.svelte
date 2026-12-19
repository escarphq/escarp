<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		title: string;
		message: string;
		onretry: () => void;
	}

	let { title, message, onretry }: Props = $props();
</script>

<div class="load-failure">
	<FormAlert {title} {message} />
	<div>
		<Button onclick={onretry}>{m.common_try_again()}</Button>
	</div>
</div>

<style>
	.load-failure {
		display: grid;
		gap: var(--space-3);
	}
</style>
