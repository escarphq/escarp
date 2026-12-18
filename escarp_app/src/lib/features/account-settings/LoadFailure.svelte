<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';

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
		<Button onclick={onretry}>Try again</Button>
	</div>
</div>

<style>
	.load-failure {
		display: grid;
		gap: var(--space-3);
	}
</style>
