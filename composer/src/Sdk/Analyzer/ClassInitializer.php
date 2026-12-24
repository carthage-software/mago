<?php

declare(strict_types=1);

namespace Mago\Sdk\Analyzer;

use Mago\Sdk\Exception\InvalidArgumentException;

/**
 * Selects a method that a framework runs before any other method of a class.
 *
 * Exact classes also match their subclasses and implementations.
 *
 * @api
 */
final class ClassInitializer
{
    public readonly ClassTarget $class;

    /**
     * @var non-empty-string
     */
    public readonly string $method;

    public function __construct(string|ClassTarget $class, string $method)
    {
        if ($method === '') {
            throw new InvalidArgumentException('A class initializer requires a method name.');
        }

        $this->class = $class instanceof ClassTarget ? $class : ClassTarget::exact($class);
        $this->method = $method;
    }
}
