<?php

/**
 * @return array{scheme?: string, host?: string, port?: int, path?: string, query?: string, fragment?: string, user?: string, pass?: string}
 */
function all_components(string $url): array
{
    $components = parse_url($url, -2);
    if (false === $components) {
        return [];
    }

    return $components;
}
