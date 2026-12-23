<?php

declare(strict_types=1);

interface IntersectedTemplateSheet
{
    public function total(): int;
}

/**
 * @template T
 *
 * @param T&IntersectedTemplateSheet $sheet
 */
function method_of_class_intersected_with_unbounded_template(object $sheet): int
{
    return $sheet->total();
}

/**
 * @template T of object
 *
 * @param T&IntersectedTemplateSheet $sheet
 */
function method_of_class_intersected_with_object_template(object $sheet): int
{
    return $sheet->total();
}

/**
 * @template T
 * @template U of T
 *
 * @param U&IntersectedTemplateSheet $sheet
 */
function method_of_class_intersected_with_nested_template(object $sheet): int
{
    return $sheet->total();
}
