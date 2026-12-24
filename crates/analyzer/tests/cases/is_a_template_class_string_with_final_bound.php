<?php

declare(strict_types=1);

final class IsATemplateFinalBound
{
}

/**
 * @template T of IsATemplateFinalBound
 *
 * @param class-string<T> $candidate
 * @param class-string<T> $expected
 *
 * @return class-string<T>
 */
function is_a_template_final_bound(string $candidate, string $expected): string
{
    if (is_a($candidate, $expected, true)) {
        return $expected;
    }

    return $candidate;
}
