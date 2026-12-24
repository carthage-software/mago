<?php

declare(strict_types=1);

namespace Mago\Sdk\Analyzer;

use Mago\Sdk\Exception\InvalidArgumentException;

/**
 * Selects attributed methods that a framework runs before any other method of a class.
 *
 * Exact classes also match their subclasses and implementations. Methods from traits count;
 * private methods declared in a parent class do not.
 *
 * @api
 */
final class AttributedClassInitializer
{
    public readonly ClassTarget $class;

    /**
     * @var non-empty-string
     */
    public readonly string $attribute;

    public function __construct(string|ClassTarget $class, string $attribute)
    {
        if ($attribute === '') {
            throw new InvalidArgumentException('An attributed class initializer requires an attribute class name.');
        }

        $this->class = $class instanceof ClassTarget ? $class : ClassTarget::exact($class);
        $this->attribute = $attribute;
    }
}
