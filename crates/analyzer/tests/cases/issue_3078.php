<?php

declare(strict_types=1);

/**
 * @param non-empty-array<int|string, mixed> $ms
 */
function issue_3078(array $ms, string $var): string
{
    if (!array_key_exists($var, $ms)) {
        exit();
    }

    /** @mago-expect analysis:mixed-assignment */
    $i = $ms[$var];
    $html = '';
    if (isset($i['info'])) {
        if (is_array($i['info'])) {
            /** @mago-expect analysis:mixed-assignment */
            foreach ($i['info'] as $b) {
                $html .= (string) $b;
            }
        }
    }

    return $html;
}

/**
 * @param ArrayAccess<string, mixed> $object
 */
function issue_3078_array_access(ArrayAccess $object): int
{
    if (isset($object['count']) && is_int($object['count'])) {
        return $object['count'];
    }

    return 0;
}

function issue_3078_take(mixed $_value): void
{
}

function issue_3078_negated_check(mixed $entry): void
{
    if (isset($entry['in-reply-to'][0])) {
        if (is_string($entry['in-reply-to'][0])) {
            issue_3078_take($entry['in-reply-to'][0]);
        } elseif (isset($entry['in-reply-to'][0]['value'])) {
            issue_3078_take($entry['in-reply-to'][0]['value']);
        }
    }
}
