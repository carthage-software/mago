<?php

declare(strict_types=1);

/**
 * @return list<array<string, mixed>>
 */
function txt_records(string $host): array
{
    return dns_get_record($host, DNS_TXT) ?: [];
}

/**
 * @return list<array<string, mixed>>
 */
function authoritative_servers(string $host): array
{
    $authoritative = [];
    $additional = [];
    dns_get_record($host, DNS_A, $authoritative, $additional);

    return [...$authoritative, ...$additional];
}
