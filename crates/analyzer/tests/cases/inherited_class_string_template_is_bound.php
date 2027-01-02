<?php

declare(strict_types=1);

/**
 * @template T
 */
interface InheritedClassStringReader
{
    /** @return T */
    public function read(): mixed;
}

/**
 * @template K of object
 *
 * @extends InheritedClassStringReader<class-string<K>>
 */
interface InheritedClassStringClassReader extends InheritedClassStringReader {}

/**
 * @implements InheritedClassStringClassReader<Exception>
 */
abstract class InheritedClassStringExceptionReader implements InheritedClassStringClassReader {}

/**
 * @template U of object
 *
 * @implements InheritedClassStringClassReader<U>
 */
abstract class InheritedClassStringGenericReader implements InheritedClassStringClassReader {}

/**
 * @extends InheritedClassStringGenericReader<RuntimeException>
 */
abstract class InheritedClassStringRuntimeExceptionReader extends InheritedClassStringGenericReader {}

/** @return class-string<Exception> */
function inherited_class_string_of_an_interface(InheritedClassStringExceptionReader $reader): string
{
    return $reader->read();
}

/** @return class-string<RuntimeException> */
function inherited_class_string_through_two_parents(InheritedClassStringRuntimeExceptionReader $reader): string
{
    return $reader->read();
}
