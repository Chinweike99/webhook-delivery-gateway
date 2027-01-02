terraform {
  required_version = ">= 1.5.0"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }
}

provider "aws" {
  region = var.aws_region
}

variable "aws_region" {
  default = "us-east-1"
}

variable "my_ip" {
  description = "Your public IPv4 address for restricted SSH access"
  type        = string
}

variable "key_name" {
  description = "Name of an existing AWS EC2 Key Pair in us-east-1"
  type        = string
}

# ==========================================
# 1. PRIVATE CONTAINER REGISTRIES (AWS ECR)
# ==========================================
resource "aws_ecr_repository" "services" {
  for_each             = toset(["webhook-registry-service", "webhook-delivery-service"])
  name                 = each.key
  image_tag_mutability = "MUTABLE"
  force_delete         = true

  image_scanning_configuration {
    scan_on_push = true
  }
}

resource "aws_ecr_lifecycle_policy" "cleanup" {
  for_each   = aws_ecr_repository.services
  repository = each.value.name

  policy = jsonencode({
    rules = [{
      rulePriority = 1
      description  = "Keep only the 5 most recent images"
      selection = {
        tagStatus   = "any"
        countType   = "imageCountMoreThan"
        countNumber = 5
      }
      action = { type = "expire" }
    }]
  })
}

# ==========================================
# 2. IAM ROLE FOR EC2 TO PULL FROM ECR
# ==========================================
resource "aws_iam_role" "ec2_ecr_role" {
  name = "webhook-gateway-ec2-ecr-role"

  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Action    = "sts:AssumeRole"
      Effect    = "Allow"
      Principal = { Service = join(".", ["ec2", "amazonaws", "com"]) }
    }]
  })
}

resource "aws_iam_role_policy_attachment" "ecr_read" {
  role       = aws_iam_role.ec2_ecr_role.name
  policy_arn = "arn:aws:iam::aws:policy/AmazonEC2ContainerRegistryReadOnly"
}

resource "aws_iam_instance_profile" "ec2_profile" {
  name = "webhook-gateway-ec2-profile"
  role = aws_iam_role.ec2_ecr_role.name
}

# ==========================================
# 3. SECURITY GROUP (LEAST-PRIVILEGE FIREWALL)
# ==========================================
resource "aws_security_group" "gateway_sg" {
  name        = "webhook-gateway-sg"
  description = "Allow HTTP to Nginx and restricted SSH"

  ingress {
    description = "Public HTTP to Nginx Gateway"
    from_port   = 80
    to_port     = 80
    protocol    = "tcp"
    cidr_blocks = ["0.0.0.0/0"]
  }

  ingress {
    description = "Restricted SSH access"
    from_port   = 22
    to_port     = 22
    protocol    = "tcp"
    cidr_blocks = ["${var.my_ip}/32"]
  }

  egress {
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }
}

# ==========================================
# 4. UBUNTU EC2 INSTANCE + DOCKER BOOTSTRAP
# ==========================================
data "aws_ami" "ubuntu" {
  most_recent = true
  owners      = ["099720109477"] # Canonical

  filter {
    name   = "name"
    values = ["ubuntu/images/hvm-ssd-gp3/ubuntu-noble-24.04-amd64-server-*"]
  }
}

resource "aws_instance" "app_server" {
  ami                    = data.aws_ami.ubuntu.id
  instance_type          = "t3.small"
  key_name               = var.key_name
  vpc_security_group_ids = [aws_security_group.gateway_sg.id]
  iam_instance_profile   = aws_iam_instance_profile.ec2_profile.name

  user_data = <<-EOF
              #!/bin/bash
              apt-get update -y
              apt-get install -y docker.io docker-compose-v2
              systemctl enable --now docker
              usermod -aG docker ubuntu
              snap install aws-cli --classic
              mkdir -p /home/ubuntu/webhook-delivery-gateway/gateway
              chown -R ubuntu:ubuntu /home/ubuntu/webhook-delivery-gateway
              EOF

  tags = {
    Name = "webhook-delivery-gateway"
  }
}

# ==========================================
# OUTPUTS
# ==========================================
output "ec2_public_ip" {
  value = aws_instance.app_server.public_ip
}

output "ecr_registry_url" {
  value = split("/", aws_ecr_repository.services["webhook-registry-service"].repository_url)[0]
}
