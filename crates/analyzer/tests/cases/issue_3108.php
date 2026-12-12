<?php

declare(strict_types=1);

function issue_3108_column_length(string $type): string|false
{
    strtok($type, '()');

    return strtok('()');
}

/**
 * @return list<string>
 */
function issue_3108_tokens(string $text): array
{
    $tokens = [];
    $token = strtok($text, ' ');
    while ($token !== false) {
        $tokens[] = $token;
        $token = strtok(' ');
    }

    return $tokens;
}
