<?php

declare(strict_types=1);

/** @return list<string> */
function functions_of_the_last_error(): array
{
    $error = error_get_last();
    if ($error === null || !isset($error['trace'])) {
        return [];
    }

    $functions = [];
    foreach ($error['trace'] as $frame) {
        $functions[] = $frame['function'];
    }

    return $functions;
}

function last_error_has_a_trace(): bool
{
    return ($error = error_get_last()) !== null && array_key_exists('trace', $error);
}
