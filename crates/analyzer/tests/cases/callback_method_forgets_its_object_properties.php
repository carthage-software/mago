<?php

declare(strict_types=1);

final class CallbackMethodCounter
{
    public bool $negative = false;

    public function add(int $value): int
    {
        $this->negative = $value < 0;

        return $value;
    }
}

/**
 * @param list<int> $values
 */
function callback_method_through_callable_array(CallbackMethodCounter $counter, array $values): void
{
    $counter->negative = false;
    array_map([$counter, 'add'], $values);

    if ($counter->negative) {
        echo 'negative';
    }
}

/**
 * @param list<int> $values
 */
function callback_method_through_first_class_callable(CallbackMethodCounter $counter, array $values): void
{
    $counter->negative = false;
    array_map($counter->add(...), $values);

    if ($counter->negative) {
        echo 'negative';
    }
}

final class CallbackMethodStoredHandler
{
    private ?XMLParser $parser = null;

    public function parse(string $xml): void
    {
        $this->parser = xml_parser_create();
        xml_set_character_data_handler($this->parser, [$this, 'text']);
        xml_parse($this->parser, $xml);
    }

    public function text(): void
    {
    }
}
