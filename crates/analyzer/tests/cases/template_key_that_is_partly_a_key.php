<?php

declare(strict_types=1);

namespace TemplateKeyThatIsPartlyAKey;

/**
 * @template K of string|null
 *
 * @param K $key
 * @param array<string, string> $names
 *
 * @return array<string, string>
 */
function write($key, array $names): array
{
    $names[$key] = 'x'; // @mago-expect analysis:possibly-null-array-index

    return $names;
}

/**
 * @template K of int|string
 *
 * @param K $key
 *
 * @return array<K, string>
 */
function keep_the_template($key): array
{
    $names = [];
    $names[$key] = 'x';

    return $names;
}
