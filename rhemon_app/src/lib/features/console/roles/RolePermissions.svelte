<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { Check, Minus } from '@lucide/svelte';
	import Button from '#lib/components/ui/Button.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import type { CatalogPermission, Role } from './api.ts';
	import { describePermission } from './permission-texts.ts';
	import PermissionText from './PermissionText.svelte';

	interface Props {
		role: Role;
		catalog: readonly CatalogPermission[];
		editable: boolean;
		locked: boolean;
		pending: string | null;
		onchange: (permission: CatalogPermission, granted: boolean) => void;
	}

	let { role, catalog, editable, locked, pending, onchange }: Props = $props();

	const access = getConsoleAccess();
</script>

<ul>
	{#each catalog as permission (permission.key)}
		{@const granted = role.permissions.includes(permission.key)}
		{@const held = access.can(permission.key)}
		<li>
			<PermissionText
				{permission}
				note={editable && !held ? m.console_roles_not_held() : undefined}
			/>
			<span class={['state', { granted }]}>
				{#if granted}
					<Check class="state-icon" aria-hidden="true" />
					{m.console_roles_granted()}
				{:else}
					<Minus class="state-icon" aria-hidden="true" />
					{m.console_roles_not_granted()}
				{/if}
			</span>
			{#if editable}
				<Button
					disabled={locked || !held}
					pending={pending === permission.key}
					aria-label={granted
						? m.console_roles_revoke_label({ permission: describePermission(permission).label })
						: m.console_roles_grant_label({ permission: describePermission(permission).label })}
					onclick={() => onchange(permission, !granted)}
				>
					{granted ? m.console_roles_revoke() : m.console_roles_grant()}
				</Button>
			{/if}
		</li>
	{/each}
</ul>

<style>
	ul {
		margin: 0;
		padding: 0;
		border-block-start: var(--border-width-thin) solid var(--color-border);
		list-style: none;
	}

	li {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		gap: var(--space-2) var(--space-4);
		align-items: center;
		padding-block: var(--space-3);
	}

	li + li {
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	li > :global(.permission) {
		grid-column: 1 / -1;
	}

	.state {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.granted {
		color: var(--color-success);
		font-weight: var(--font-weight-medium);
	}

	.state :global(.state-icon) {
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
	}

	@media (width >= 48rem) {
		li {
			grid-template-columns: minmax(0, 1fr) var(--size-footer-group) var(--size-footer-group);
		}

		li > :global(.permission) {
			grid-column: auto;
		}

		li > :global(button) {
			justify-self: end;
		}
	}
</style>
