<?php

declare(strict_types=1);

final class NullsafeOffsetAddress
{
    public string $email = 'a@example.com';
    public function email(): string { return 'a@example.com'; }
}
final class NullsafeOffsetEnvelope
{
    /** @return list<NullsafeOffsetAddress> */
    public function recipients(): array { return [new NullsafeOffsetAddress()]; }
    /** @return list<null|NullsafeOffsetAddress> */
    public function maybe(): array { return [new NullsafeOffsetAddress()]; }
    /** @var list<NullsafeOffsetAddress> */
    public array $to = [];
}
final class NullsafeOffsetMessage { public function envelope(): NullsafeOffsetEnvelope { return new NullsafeOffsetEnvelope(); } }

function nullsafe_offset_method_chain(null|NullsafeOffsetMessage $message): null|string
{
    return $message?->envelope()->recipients()[0]->email();
}

function nullsafe_offset_property_chain(null|NullsafeOffsetMessage $message): null|string
{
    return $message?->envelope()->to[0]->email;
}

function nullsafe_offset_nullable_values(null|NullsafeOffsetMessage $message): null|string
{
    return $message?->envelope()->maybe()[0]->email();
}
