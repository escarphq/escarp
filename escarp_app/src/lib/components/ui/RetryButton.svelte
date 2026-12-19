<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	interface Props {
		onretry?: () => void;
	}

	let { onretry = () => location.reload() }: Props = $props();
</script>

<button type="button" class="retry" onclick={onretry}>{m.common_try_again()}</button>

<style>
	.retry {
		padding: 0;
		border: 0;
		background: none;
		color: var(--color-accent);
		font: inherit;
		text-decoration: underline;
		cursor: pointer;
	}

	.retry:hover {
		color: var(--color-accent-hover);
	}
</style>
