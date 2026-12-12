import React, {
  forwardRef,
  useEffect,
  useRef,
  useCallback,
  type HTMLAttributes,
  type ReactNode,
  type FocusEvent,
  type KeyboardEvent,
} from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { cn } from '@/utils/cn';
import { X } from 'lucide-react';
import { createPortal } from 'react-dom';

export type ModalSize = 'sm' | 'md' | 'lg' | 'xl' | 'full';

export interface ModalProps extends HTMLAttributes<HTMLDivElement> {
  open: boolean;
  onClose: () => void;
  title?: string;
  description?: string;
  size?: ModalSize;
  closeOnOverlayClick?: boolean;
  closeOnEscape?: boolean;
  showCloseButton?: boolean;
  children: ReactNode;
  footer?: ReactNode;
}

export interface ModalHeaderProps extends HTMLAttributes<HTMLDivElement> {
  title?: string;
  description?: string;
  children?: ReactNode;
}

export interface ModalContentProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
}

export interface ModalFooterProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
}

export interface ModalCloseProps extends HTMLAttributes<HTMLButtonElement> {}

const sizeStyles: Record<ModalSize, string> = {
  sm: 'max-w-sm',
  md: 'max-w-md',
  lg: 'max-w-lg',
  xl: 'max-w-xl',
  full: 'max-w-[90vw] max-h-[90vh]',
};

const focusableElementsSelector = [
  'a[href]',
  'area[href]',
  'input:not([disabled]):not([type="hidden"]):not([aria-hidden])',
  'select:not([disabled]):not([aria-hidden])',
  'textarea:not([disabled]):not([aria-hidden])',
  'button:not([disabled]):not([aria-hidden])',
  'iframe',
  'object',
  'embed',
  '[contenteditable]',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll(focusableElementsSelector)) as HTMLElement[];
}

function trapFocus(container: HTMLElement, event: globalThis.KeyboardEvent) {
  if (event.key !== 'Tab') return;

  const focusableElements = getFocusableElements(container);
  if (focusableElements.length === 0) return;

  const firstElement = focusableElements[0];
  const lastElement = focusableElements[focusableElements.length - 1];

  if (event.shiftKey) {
    if (document.activeElement === firstElement) {
      event.preventDefault();
      lastElement.focus();
    }
  } else {
    if (document.activeElement === lastElement) {
      event.preventDefault();
      firstElement.focus();
    }
  }
}

const ModalBase = forwardRef<HTMLDivElement, ModalProps>(
  (
    {
      open,
      onClose,
      title,
      description,
      size = 'md',
      closeOnOverlayClick = true,
      closeOnEscape = true,
      showCloseButton = true,
      children,
      footer,
      className,
      id,
      ...props
    },
    ref,
  ) => {
    const modalRef = useRef<HTMLDivElement>(null);
    const previousActiveElement = useRef<HTMLElement | null>(null);
    const generatedId = React.useId();
    const modalId = id || `modal-${generatedId}`;
    const titleId = title ? `${modalId}-title` : undefined;
    const descriptionId = description ? `${modalId}-description` : undefined;

    const handleKeyDown = useCallback(
      (event: globalThis.KeyboardEvent) => {
        if (event.key === 'Escape' && closeOnEscape) {
          onClose();
        }
        if (event.key === 'Tab' && modalRef.current) {
          trapFocus(modalRef.current, event);
        }
      },
      [closeOnEscape, onClose],
    );

    const handleOverlayClick = useCallback(
      (event: React.MouseEvent) => {
        if (closeOnOverlayClick && event.target === event.currentTarget) {
          onClose();
        }
      },
      [closeOnOverlayClick, onClose],
    );

    useEffect(() => {
      if (open) {
        previousActiveElement.current = document.activeElement as HTMLElement;
        document.body.style.overflow = 'hidden';
        document.addEventListener('keydown', handleKeyDown);
        modalRef.current?.focus();

        const focusableElements = getFocusableElements(modalRef.current!);
        focusableElements[0]?.focus();
      } else {
        document.body.style.overflow = '';
        document.removeEventListener('keydown', handleKeyDown);
        previousActiveElement.current?.focus();
      }

      return () => {
        document.body.style.overflow = '';
        document.removeEventListener('keydown', handleKeyDown);
      };
    }, [open, handleKeyDown]);

    if (!open) return null;

    const modalContent = (
      <div
        ref={modalRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={descriptionId}
        tabIndex={-1}
        className={cn(
          'relative w-full rounded-2xl glass-modal',
          'max-h-[90vh] flex flex-col overflow-hidden',
          'focus:outline-none',
          sizeStyles[size],
          className,
        )}
        onKeyDown={(e) => handleKeyDown(e.nativeEvent)}
        {...props}
      >
        {/* Specular neon top edge */}
        <div
          className="h-[2px] w-full shrink-0"
          style={{
            background:
              'linear-gradient(90deg, transparent, var(--color-quanteon-primary), var(--color-quanteon-highlight), transparent)',
          }}
        />
        {(title || showCloseButton) && (
          <div className="flex items-start justify-between gap-4 px-5 sm:px-6 py-4 border-b border-quanteon-border/50 shrink-0">
            <div className="flex-1 min-w-0">
              {title && (
                <h2 id={titleId} className="text-quanteon-text-primary text-lg font-semibold">
                  {title}
                </h2>
              )}
              {description && (
                <p id={descriptionId} className="text-quanteon-text-secondary text-sm mt-1">
                  {description}
                </p>
              )}
            </div>
            {showCloseButton && (
              <button
                type="button"
                onClick={onClose}
                className="flex-shrink-0 p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40"
                aria-label="Close modal"
              >
                <X className="h-5 w-5" />
              </button>
            )}
          </div>
        )}
        <div className="p-5 sm:p-6 overflow-y-auto flex-1">{children}</div>
        {footer && (
          <div className="flex items-center justify-end gap-3 px-5 sm:px-6 py-4 border-t border-quanteon-border/50 bg-quanteon-bg-secondary/40 shrink-0">
            {footer}
          </div>
        )}
      </div>
    );

    return createPortal(
      <AnimatePresence>
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.2 }}
          className="fixed inset-0 z-50 flex items-center justify-center p-4"
          onClick={handleOverlayClick}
          role="presentation"
        >
          <motion.div
            className="fixed inset-0 bg-black/65 backdrop-blur-md"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            aria-hidden="true"
          />
          {modalContent}
        </motion.div>
      </AnimatePresence>,
      document.body,
    );
  },
);

ModalBase.displayName = 'Modal';

export const ModalHeader = forwardRef<HTMLDivElement, ModalHeaderProps>(
  ({ title, description, children, className, ...props }, ref) => (
    <div
      ref={ref}
      className={cn('flex items-start justify-between gap-4', className)}
      {...props}
    >
      <div className="flex-1">
        {title && <h2 className="text-quanteon-text-primary text-lg font-semibold">{title}</h2>}
        {description && <p className="text-quanteon-text-secondary text-sm mt-1">{description}</p>}
      </div>
      {children}
    </div>
  ),
);

ModalHeader.displayName = 'ModalHeader';

export const ModalContent = forwardRef<HTMLDivElement, ModalContentProps>(
  ({ children, className, ...props }, ref) => (
    <div ref={ref} className={cn('text-quanteon-text-primary', className)} {...props}>
      {children}
    </div>
  ),
);

ModalContent.displayName = 'ModalContent';

export const ModalFooter = forwardRef<HTMLDivElement, ModalFooterProps>(
  ({ children, className, ...props }, ref) => (
    <div
      ref={ref}
      className={cn('flex items-center justify-end gap-2', className)}
      {...props}
    >
      {children}
    </div>
  ),
);

ModalFooter.displayName = 'ModalFooter';

export const ModalClose = forwardRef<HTMLButtonElement, ModalCloseProps>(
  ({ className, onClick, ...props }, ref) => (
    <button
      ref={ref}
      type="button"
      onClick={onClick}
      className={cn(
        'p-1.5 rounded-lg text-quanteon-text-secondary hover:text-quanteon-text-primary hover:bg-quanteon-bg-secondary transition-colors',
        'focus:outline-none focus:ring-2 focus:ring-quanteon-primary/40',
        className,
      )}
      aria-label="Close"
      {...props}
    >
      <X className="h-5 w-5" />
    </button>
  ),
);

ModalClose.displayName = 'ModalClose';

ModalBase.displayName = 'Modal';

export const Modal = Object.assign(ModalBase, {
  Header: ModalHeader,
  Content: ModalContent,
  Footer: ModalFooter,
  Close: ModalClose,
});