<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { getAccountSession } from '#lib/features/auth/account-session.svelte.ts';

	interface Props {
		layout?: 'bar' | 'list';
	}

	let { layout = 'bar' }: Props = $props();

	const session = getAccountSession();

	async function signOut() {
		if (session.signingOut) return;
		const result = await session.signOut();
		if (!result.ok) console.error('Signing out failed.', result.failure);
	}
</script>

{#if session.status === 'signed-in' && session.account}
	<div class={['account-links', layout]}>
		<p class="account-name">
			<span class="visually-hidden">Signed in as</span>
			{session.account.displayName}
		</p>
		<button
			type="button"
			class="outlined"
			aria-disabled={session.signingOut ? 'true' : undefined}
			onclick={signOut}
		>
			{session.signingOut ? 'Signing out…' : 'Sign out'}
		</button>
	</div>
{:else}
	<div
		class={['account-links', layout, { pending: session.status === 'unknown' }]}
		inert={session.status === 'unknown'}
	>
		<a class="sign-in" href={resolve('/login')}>Sign in</a>
		<a class="outlined" href={resolve('/register')}>Create account</a>
	</div>
{/if}

<style>
	.account-links {
		display: flex;
		align-items: center;
		gap: var(--space-4);
	}

	.pending {
		visibility: hidden;
	}

	.list {
		flex-direction: column;
		align-items: stretch;
		gap: var(--space-2);
	}

	a,
	button,
	.account-name {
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

	.account-name {
		max-inline-size: var(--size-account-name);
		overflow: hidden;
		text-overflow: ellipsis;
		display: block;
		line-height: var(--size-control-sm);
	}

	.sign-in:hover {
		color: var(--color-text);
		text-decoration: underline;
	}

	.outlined {
		padding-inline: var(--space-3);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-md);
		background-color: transparent;
		cursor: pointer;
		transition: border-color var(--duration-fast) var(--easing-standard);
	}

	.outlined:hover {
		border-color: var(--color-text);
		color: var(--color-text);
	}

	button[aria-disabled='true'] {
		cursor: progress;
	}

	.list a,
	.list button,
	.list .account-name {
		block-size: var(--size-control);
		font-size: var(--font-size-md);
	}

	.list .sign-in,
	.list .account-name {
		justify-content: flex-start;
		max-inline-size: none;
		line-height: var(--size-control);
	}
</style>
