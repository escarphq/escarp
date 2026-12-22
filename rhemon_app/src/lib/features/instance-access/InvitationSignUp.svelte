<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import Button from '#lib/components/ui/Button.svelte';
	import type { VerificationEmailRequest } from '#lib/features/auth/api.ts';
	import AuthPage from '#lib/features/auth/AuthPage.svelte';
	import { focusElement } from '#lib/features/auth/focus.ts';
	import RegistrationForm from '#lib/features/auth/RegistrationForm.svelte';
	import RegistrationReceived from '#lib/features/auth/RegistrationReceived.svelte';
	import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { InvitationCheck } from './api.ts';
	import InvitationCodeForm from './InvitationCodeForm.svelte';

	interface Props {
		title: string;
		heading: string;
		initialCode?: string;
		codeHeading?: string;
		introduction?: Snippet;
		start?: Snippet;
		notes?: Snippet;
	}

	type Step =
		| { kind: 'code'; problem: string | null }
		| { kind: 'register'; code: string; check: InvitationCheck }
		| { kind: 'received'; registration: VerificationEmailRequest };

	const expiryFormat = localizedDateTimeFormat({ dateStyle: 'long' });

	let { title, heading, initialCode, codeHeading, introduction, start, notes }: Props = $props();

	let step = $state<Step>({ kind: 'code', problem: null });
	let headingElement = $state<HTMLHeadingElement>();
	let checkedOnce = $state(false);

	const currentHeading = $derived(
		step.kind === 'register'
			? m.account_create()
			: step.kind === 'received'
				? m.auth_register_check_email()
				: heading
	);

	async function show(next: Step) {
		step = next;
		checkedOnce = true;
		await focusElement(() => headingElement);
	}

	function showRegistration(code: string, check: InvitationCheck) {
		return show({ kind: 'register', code, check });
	}

	function showReceived(registration: VerificationEmailRequest) {
		return show({ kind: 'received', registration });
	}

	function showCode(problem: string | null) {
		return show({ kind: 'code', problem });
	}

	function formatExpiry(timestamp: string): string {
		return expiryFormat().format(new Date(timestamp));
	}
</script>

<AuthPage {title} heading={currentHeading} bind:headingElement aside={notes}>
	{#snippet lead()}
		{#if step.kind === 'register'}
			<p>{m.invitation_accepted()}</p>
			{#if step.check.kind === 'personal'}
				<p>{m.invitation_personal_hint()}</p>
			{/if}
			{#if step.check.expiresAt}
				<p>{m.invitation_expires({ date: formatExpiry(step.check.expiresAt) })}</p>
			{/if}
		{:else if step.kind === 'received'}
			<p>
				<InlineMessage message={(email: string) => m.auth_register_sending({ email })}>
					<strong>{step.registration.email}</strong>
				</InlineMessage>
			</p>
		{:else}
			{@render introduction?.()}
		{/if}
	{/snippet}

	{#if step.kind === 'register'}
		<RegistrationForm
			invitationCode={step.code}
			onregistered={showReceived}
			oninvitationrejected={showCode}
		/>
		<div>
			<Button variant="secondary" onclick={() => showCode(null)}>
				{m.invitation_use_other_code()}
			</Button>
		</div>
	{:else if step.kind === 'received'}
		<RegistrationReceived registration={step.registration} />
	{:else}
		{@render start?.()}
		<section class="code" aria-label={codeHeading ? undefined : m.invitation_code()}>
			{#if codeHeading}
				<h2>{codeHeading}</h2>
			{/if}
			<InvitationCodeForm
				initialCode={checkedOnce ? undefined : initialCode}
				problem={step.problem}
				oncheck={showRegistration}
			/>
		</section>
		{#if !start}
			<p class="alternate">
				{m.auth_register_have_account()} <a href={resolve('/login')}>{m.account_sign_in()}</a>
			</p>
		{/if}
	{/if}
</AuthPage>

<style>
	strong {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
		overflow-wrap: anywhere;
	}

	.code {
		display: grid;
		gap: var(--space-4);
	}

	h2 {
		font-size: var(--font-size-lg);
		font-weight: var(--font-weight-semibold);
	}

	.code:not(:first-child) {
		padding-block-start: var(--space-5);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}
</style>
