<?php

declare(strict_types=1);

/**
 * @return non-empty-list<string>
 */
function csv_fields(): array
{
    return str_getcsv('a,b', ',', '"', '');
}

/**
 * @return array{null}
 */
function csv_blank(): array
{
    return str_getcsv("\n", ',', '"', '');
}

/**
 * @return list<string|null>
 */
function csv_any(string $line): array
{
    return str_getcsv($line, ',', '"', '');
}

/**
 * @return non-empty-list<string>
 */
function csv_any_strings(string $line): array
{
    // @mago-expect analysis:invalid-return-statement
    return str_getcsv($line, ',', '"', '');
}
