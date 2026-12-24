<?php

namespace Fixture;

use Exception;

/**
 * @param list<array<string, mixed>|object> $rows
 *
 * @throws Exception
 */
function databases(array $rows): mixed
{
    $result = current($rows);
    if (! isset($result['databases']) || ! is_array($result['databases'])) {
        throw new Exception('Missing databases.');
    }

    return $result['databases'];
}

function name(object $result): mixed
{
    if (isset($result['name'])) {
        return $result['name'];
    }

    return null;
}
