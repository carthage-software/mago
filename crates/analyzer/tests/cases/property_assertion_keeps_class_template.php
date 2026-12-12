<?php

declare(strict_types=1);

/**
 * @template T
 */
final class AssertedTemplateBox
{
    /**
     * @var T|null
     */
    public mixed $value;

    /**
     * @param T|null $value
     */
    public function __construct(mixed $value)
    {
        $this->value = $value;
    }

    /**
     * @psalm-assert-if-true !null $this->value
     */
    public function hasValue(): bool
    {
        return $this->value !== null;
    }
}

/**
 * @param AssertedTemplateBox<string> $box
 */
function asserted_template_box_length(AssertedTemplateBox $box): int
{
    if ($box->hasValue()) {
        return strlen($box->value);
    }

    return 0;
}
