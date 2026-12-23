<?php

declare(strict_types=1);

final class PropertiesOfTemplateFinal
{
    public int $a = 1;
    public string $c = 'c';
}

class PropertiesOfTemplateOpen
{
    public int $b = 1;
}

/**
 * @template T of PropertiesOfTemplateFinal
 *
 * @param T $object
 *
 * @return array{a: int, c: string}
 */
function properties_of_template_of_final_class(object $object): array
{
    /** @var properties-of<T> $vars */
    $vars = get_object_vars($object);

    return $vars;
}

/**
 * @template T of PropertiesOfTemplateFinal
 *
 * @param T $object
 *
 * @return array<string, int|string>
 */
function public_properties_of_template_of_final_class(object $object): array
{
    /** @var public-properties-of<T> $vars */
    $vars = get_object_vars($object);

    return $vars;
}

/**
 * @template T of PropertiesOfTemplateOpen
 *
 * @param T $object
 */
function properties_of_template_of_open_class(object $object): int
{
    /** @var properties-of<T> $vars */
    $vars = get_object_vars($object);

    return $vars['b'];
}
