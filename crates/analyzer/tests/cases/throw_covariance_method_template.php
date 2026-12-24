<?php

declare(strict_types=1);

/**
 * @template-covariant E of Throwable
 */
interface MethodTemplateCommand
{
    /**
     * @return E
     */
    public function failure(): Throwable;
}

interface MethodTemplateBus
{
    /**
     * @template E of Throwable
     *
     * @param MethodTemplateCommand<E> ...$commands
     *
     * @throws E
     */
    public function dispatch(MethodTemplateCommand ...$commands): void;
}

final class MethodTemplateSyncBus implements MethodTemplateBus
{
    /**
     * @template E of Throwable
     *
     * @param MethodTemplateCommand<E> ...$commands
     *
     * @throws E
     */
    public function dispatch(MethodTemplateCommand ...$commands): void
    {
    }
}

final class MethodTemplateRenamedBus implements MethodTemplateBus
{
    /**
     * @template T of Throwable
     *
     * @param MethodTemplateCommand<T> ...$commands
     *
     * @throws T
     */
    public function dispatch(MethodTemplateCommand ...$commands): void
    {
    }
}

final class MethodTemplateWiderBus implements MethodTemplateBus
{
    /**
     * @template E of Throwable
     *
     * @param MethodTemplateCommand<E> ...$commands
     *
     * @throws E|LogicException
     */
    public function dispatch(MethodTemplateCommand ...$commands): void
    {
    }
}
