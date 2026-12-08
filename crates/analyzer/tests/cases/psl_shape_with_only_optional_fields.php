<?php

namespace Psl\Type {
    /**
     * @template-covariant T
     */
    interface TypeInterface
    {
        /**
         * @return T
         */
        public function assert(mixed $value): mixed;
    }

    /**
     * @template Tk of array-key
     * @template Tv
     *
     * @param array<Tk, TypeInterface<Tv>> $elements
     *
     * @return TypeInterface<array<Tk, Tv>>
     */
    function shape(array $elements, bool $allowUnknownFields = false): TypeInterface
    {
        return shape($elements, $allowUnknownFields);
    }

    /**
     * @return TypeInterface<string>
     */
    function string(): TypeInterface
    {
        return string();
    }

    /**
     * @template T
     *
     * @param TypeInterface<T> $inner_type
     *
     * @return TypeInterface<T>
     */
    function optional(TypeInterface $inner_type): TypeInterface
    {
        return optional($inner_type);
    }
}

namespace App {
    use Psl\Type;

    function extra(mixed $value): string
    {
        $config = Type\shape(['extra' => Type\optional(Type\string())])->assert($value);
        $config['extra'] ??= 'none';

        return $config['extra'];
    }

    /** @return array{name: string} */
    function open(mixed $value): array
    {
        // @mago-expect analysis:invalid-return-statement
        return Type\shape(['name' => Type\string()], allowUnknownFields: true)->assert($value);
    }
}
