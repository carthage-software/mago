<?php

declare(strict_types=1);

final class TemplateIntersectedWithAClass
{
    public int $property = 1;

    public function method(): int
    {
        return 1;
    }
}

/**
 * @template V of TemplateIntersectedWithAClass|null
 *
 * @param V&TemplateIntersectedWithAClass $value
 */
function template_intersected_with_a_class_of_nullable(mixed $value): int
{
    return $value->method() + $value->property;
}

/**
 * @template V of TemplateIntersectedWithAClass|false
 *
 * @param V&TemplateIntersectedWithAClass $value
 */
function template_intersected_with_a_class_of_falsable(mixed $value): int
{
    return $value->method() + $value->property;
}
