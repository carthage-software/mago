<?php

declare(strict_types=1);

/** @param array{type: string, n: int} $address */
function match_coalesce_takes_address(array $address): int
{
    return $address['n'];
}

/** @param array{type: string, n: int}|null $address */
function match_coalesce_arm_reads_the_offset(null|array $address): string
{
    return match ($address['type'] ?? '') {
        '' => '',
        'num' => (string) match_coalesce_takes_address($address),
        default => '$',
    };
}

/** @param array{type: string, n: int}|null $address */
function match_coalesce_arm_may_be_the_fallback(null|array $address): string
{
    return match ($address['type'] ?? '') {
        // @mago-expect analysis:possibly-null-argument
        '' => (string) match_coalesce_takes_address($address),
        default => '$',
    };
}
