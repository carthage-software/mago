<?php

namespace Openssl;

#[\Mago\AvailableSince(80600)]
class OpensslException extends \Exception {}

#[\Mago\AvailableSince(80600)]
final class Psk
{
    public const MAX_PSK_LEN = 256;
    public const MAX_IDENTITY_LEN = 128;

    public readonly string $psk;
    public readonly ?string $identity;

    public function __construct(string $psk, ?string $identity = null) {}
}

#[\Mago\AvailableSince(80600)]
final class Session
{
    public readonly string $id;

    private function __construct() {}

    public function export(int $format = OPENSSL_ENCODING_PEM): string {}

    public static function import(string $data, int $format = OPENSSL_ENCODING_PEM): Session {}

    public function isResumable(): bool {}

    public function getTimeout(): int {}

    public function getCreatedAt(): int {}

    public function getProtocol(): ?string {}

    public function getCipher(): ?string {}

    public function hasTicket(): bool {}

    public function getTicketLifetimeHint(): ?int {}

    public function __serialize(): array {}

    public function __unserialize(array $data): void {}
}
