<?php

declare(strict_types=1);

function get_headers_status_line_is_found(string $url): bool
{
    $headers = get_headers($url, true);
    if ($headers === false) {
        return false;
    }

    return str_contains($headers[0], '200');
}

function get_headers_status_line(string $url, bool $associative): string
{
    $headers = get_headers($url, $associative);

    return $headers === false ? '' : $headers[0];
}

/**
 * @return list<string>
 */
function get_headers_as_list(string $url): array
{
    return get_headers($url) ?: [];
}
