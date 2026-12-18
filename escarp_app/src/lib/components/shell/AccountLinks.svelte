<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';

	interface Props {
		layout?: 'bar' | 'list';
	}

	let { layout = 'bar' }: Props = $props();
</script>

<div class={['account-links', layout]}>
	<a class="sign-in" href={resolve('/login')}>Sign in</a>
	<a class="create-account" href={resolve('/register')}>Create account</a>
</div>

<style>
	.account-links {
		display: flex;
		align-items: center;
		gap: var(--space-4);
	}

	.list {
		flex-direction: column;
		align-items: stretch;
		gap: var(--space-2);
	}

	a {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		block-size: var(--size-control-sm);
		color: var(--color-text);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
		text-decoration: none;
		white-space: nowrap;
	}

	.sign-in:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	.create-account {
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		transition: border-color var(--duration-fast) var(--easing-standard);
	}

	.create-account:hover {
		border-color: var(--color-text);
		color: var(--color-text);
	}

	.list a {
		block-size: var(--size-control);
		font-size: var(--font-size-md);
	}

	.list .sign-in {
		justify-content: flex-start;
	}
</style>
